pub mod layout;
pub mod parser;

use crate::opcodes::{AddressingMode, Operation, build_opcode_table};
use crate::utils::{DataChunk, pack16};
use crate::{
    Address, Inclusions, Instruction, Item, LdastaError, Operand, SymbolTable, WidthHint,
};
use std::collections::{HashMap, HashSet};

pub use layout::{LayoutBuilder, LayoutOutput, SectionInfo};
pub use parser::parse_lines;

fn format_scoped_name(stack: &[usize], base_name: &str) -> String {
    if stack.is_empty() {
        base_name.to_string()
    } else {
        let mut s = String::new();
        for id in stack {
            s.push('s');
            s.push_str(&id.to_string());
            s.push_str("::");
        }
        s.push_str(base_name);
        s
    }
}

pub(crate) fn resolve_scope_path(
    stack: &[usize],
    raw_ident: &str,
) -> Result<(String, usize), LdastaError> {
    let k = raw_ident.bytes().take_while(|&b| b == b'@').count();
    let base_name = &raw_ident[k..];
    if k > stack.len() {
        return Err(LdastaError::ScopeUnderflow {
            symbol: raw_ident.to_string(),
            levels: k,
            depth: stack.len(),
        });
    }
    let target_stack = &stack[..stack.len() - k];
    Ok((format_scoped_name(target_stack, base_name), k))
}

pub struct Assembler {
    pc: Address,
    values: SymbolTable,
    data_tables: HashMap<String, Vec<u8>>,
    result: Vec<u8>,
    opcode_table: HashMap<(Operation, AddressingMode), u8>,
    verbose: bool,
    scope_stack: Vec<usize>,
    next_scope_id: usize,
    declared_symbols: HashSet<String>,
    defined_labels: HashSet<String>,
}

impl Assembler {
    pub fn new() -> Assembler {
        let pc = 0x080d;
        let values = SymbolTable::new();
        let data_tables = HashMap::new();
        let result: Vec<u8> = Vec::new();
        let opcode_table = build_opcode_table();
        let verbose = false;
        Assembler {
            pc,
            values,
            data_tables,
            result,
            opcode_table,
            verbose,
            scope_stack: Vec::new(),
            next_scope_id: 0,
            declared_symbols: HashSet::new(),
            defined_labels: HashSet::new(),
        }
    }

    pub(crate) fn reset_scopes(&mut self) {
        self.scope_stack.clear();
        self.next_scope_id = 0;
    }

    pub(crate) fn prescan_items(&mut self, items: &[Item]) -> Result<(), LdastaError> {
        for item in items.iter() {
            match item {
                Item::BeginScope => {
                    let id = self.next_scope_id;
                    self.next_scope_id += 1;
                    self.scope_stack.push(id);
                }
                Item::EndScope => {
                    if self.scope_stack.pop().is_none() {
                        return Err(LdastaError::UnexpectedScopeClose);
                    }
                }
                Item::Label { v } => {
                    let (canonical, _k) = resolve_scope_path(&self.scope_stack, v)?;
                    if !self.defined_labels.insert(canonical.clone()) {
                        let base_name = v.trim_start_matches('@').to_string();
                        return Err(LdastaError::DuplicateLabel { name: base_name });
                    }
                    self.declared_symbols.insert(canonical);
                }
                Item::Assignment { l, .. } => {
                    let (canonical, _k) = resolve_scope_path(&self.scope_stack, l)?;
                    self.declared_symbols.insert(canonical);
                }
                _ => {}
            }
        }
        if !self.scope_stack.is_empty() {
            return Err(LdastaError::UnclosedScope);
        }
        Ok(())
    }

    fn resolve_identifier(&self, raw_ident: &str) -> Result<Address, LdastaError> {
        if raw_ident == "*" {
            return self
                .values
                .get("*")
                .copied()
                .ok_or_else(|| LdastaError::LabelNotFound("*".to_string()));
        }

        let (target_canonical, k) = resolve_scope_path(&self.scope_stack, raw_ident)?;
        if k >= 1 {
            return self
                .values
                .get(&target_canonical)
                .copied()
                .ok_or_else(|| LdastaError::LabelNotFound(raw_ident.to_string()));
        }

        for depth in (0..=self.scope_stack.len()).rev() {
            let candidate = format_scoped_name(&self.scope_stack[..depth], raw_ident);
            if self.declared_symbols.contains(&candidate)
                || self.values.labels.contains_key(&candidate)
            {
                return self
                    .values
                    .get(&candidate)
                    .copied()
                    .ok_or_else(|| LdastaError::LabelNotFound(raw_ident.to_string()));
            }
        }

        Err(LdastaError::LabelNotFound(raw_ident.to_string()))
    }

    fn eval_expr_in_scope(&self, e: &parser::Expression) -> Result<Address, LdastaError> {
        e.evaluate_with_resolver(&|name| self.resolve_identifier(name))
    }

    fn emit(&mut self, v: u8) {
        self.result.push(v);
        self.pc += 1;
    }
    fn eval_expr(
        &self,
        e: &parser::Expression,
        pass: usize,
    ) -> Result<Option<Address>, LdastaError> {
        match self.eval_expr_in_scope(e) {
            Ok(v) => Ok(Some(v)),
            Err(LdastaError::LabelNotFound(_)) if pass < 2 => Ok(None),
            Err(LdastaError::DivisionByZero) if pass < 2 => Ok(None),
            Err(err) => Err(err),
        }
    }
    fn assemble_instruction(
        &mut self,
        i: &Instruction,
        pass: usize,
    ) -> Result<(), LdastaError> {
        let Instruction {
            operation,
            operand,
            width,
        } = i;
        let spc = self.pc;
        let final_pass = pass == 2;

        if *operand == Operand::Implicit {
            if *width != WidthHint::Auto {
                return Err(LdastaError::InvalidAddressingMode);
            }
            if let Some(&opcode) = self.opcode_table.get(&(*operation, AddressingMode::IMP)) {
                self.emit(opcode);
            } else {
                return Err(LdastaError::InvalidAddressingMode);
            }
        } else {
            let (e, opz, opa) = match operand {
                Operand::Implicit => unreachable!(),
                Operand::Immediate { e } => {
                    (e, AddressingMode::IMM, AddressingMode::INVALID)
                }
                Operand::Absolute { e } => {
                    (e, AddressingMode::AZP, AddressingMode::ABS)
                }
                Operand::AbsoluteCommaX { e } => {
                    (e, AddressingMode::ZPX, AddressingMode::ABX)
                }
                Operand::AbsoluteCommaY { e } => {
                    (e, AddressingMode::ZPY, AddressingMode::ABY)
                }
                Operand::IndirectIndexed { e } => {
                    (e, AddressingMode::IZY, AddressingMode::INVALID)
                }
                Operand::IndexedIndirect { e } => {
                    (e, AddressingMode::IZX, AddressingMode::INVALID)
                }
                Operand::Indirect { e } => {
                    (e, AddressingMode::INVALID, AddressingMode::IND)
                }
            };

            let allows_width_hint = matches!(
                operand,
                Operand::Absolute { .. }
                    | Operand::AbsoluteCommaX { .. }
                    | Operand::AbsoluteCommaY { .. }
            );

            if !allows_width_hint && *width != WidthHint::Auto {
                return Err(LdastaError::InvalidAddressingMode);
            }

            let val = self.eval_expr(e, pass)?;
            let is_abs = matches!(operand, Operand::Absolute { .. });
            let rlop = if is_abs {
                self.opcode_table.get(&(*operation, AddressingMode::REL))
            } else {
                None
            };
            let zpop = self.opcode_table.get(&(*operation, opz));
            let absop = self.opcode_table.get(&(*operation, opa));

            match width {
                WidthHint::ZeroPage => {
                    if let Some(&opcode) = zpop {
                        let v = match val {
                            Some(v) => {
                                if final_pass && v > 0xff {
                                    return Err(LdastaError::ByteOutOfRange {
                                        pc: spc,
                                        value: v,
                                    });
                                }
                                v
                            }
                            None => 0,
                        };
                        self.emit(opcode);
                        self.emit((v & 0xff) as u8);
                    } else {
                        return Err(LdastaError::InvalidAddressingMode);
                    }
                }
                WidthHint::Word => {
                    if let Some(&opcode) = absop {
                        let v = val.unwrap_or(0);
                        self.emit(opcode);
                        self.emit((v & 0xff) as u8);
                        self.emit(((v >> 8) & 0xff) as u8);
                    } else {
                        return Err(LdastaError::InvalidAddressingMode);
                    }
                }
                WidthHint::Auto => {
                    if let Some(&opcode) = rlop {
                        self.emit(opcode);
                        if let Some(v) = val {
                            let delta = v as i32 - self.pc as i32 - 1;
                            if final_pass && (delta < -128 || delta > 127) {
                                return Err(LdastaError::BranchOutOfRange {
                                    pc: self.pc,
                                    delta,
                                });
                            }
                            self.emit((delta & 0xff) as u8);
                        } else {
                            self.emit(0);
                        }
                    } else if let Some(v) = val {
                        if v < 256 && zpop.is_some() {
                            let opcode = *zpop.unwrap();
                            self.emit(opcode);
                            self.emit(v as u8);
                        } else if let Some(&opcode) = absop {
                            self.emit(opcode);
                            self.emit((v & 0xff) as u8);
                            self.emit(((v >> 8) & 0xff) as u8);
                        } else if !final_pass && zpop.is_some() {
                            let opcode = *zpop.unwrap();
                            self.emit(opcode);
                            self.emit((v & 0xff) as u8);
                        } else {
                            return Err(LdastaError::InvalidAddressingMode);
                        }
                    } else if let Some(&opcode) = absop {
                        self.emit(opcode);
                        self.emit(0);
                        self.emit(0);
                    } else if let Some(&opcode) = zpop {
                        self.emit(opcode);
                        self.emit(0);
                    } else {
                        return Err(LdastaError::InvalidAddressingMode);
                    }
                }
            }
        }

        let e = self.result.len();
        let s = e - (self.pc as usize - spc as usize);

        if self.verbose {
            print!("{spc:04x}:");
            for v in 0..3 {
                if s + v < e {
                    print!(" {:02x}", self.result[s + v]);
                } else {
                    print!("   ");
                }
            }
            println!("  {operation:?} {operand:?}");
        }
        Ok(())
    }

    pub fn with_values(mut self, values: &SymbolTable) -> Self {
        self.values.labels.extend(values.labels.clone());
        self
    }
    pub fn with_data(mut self, tables: &Inclusions) -> Self {
        self.data_tables.extend(tables.0.clone());
        self
    }

    pub(crate) fn values(&self) -> &SymbolTable {
        &self.values
    }

    pub(crate) fn values_mut(&mut self) -> &mut SymbolTable {
        &mut self.values
    }

    pub(crate) fn assemble_items_pass(
        &mut self,
        sa: Address,
        items: &[Item],
        pass: usize,
    ) -> Result<Vec<u8>, LdastaError> {
        let (res, _) = self.assemble_items_pass_with_effective_sa(sa, items, pass)?;
        Ok(res)
    }

    pub(crate) fn assemble_items_pass_with_effective_sa(
        &mut self,
        sa: Address,
        items: &[Item],
        pass: usize,
    ) -> Result<(Vec<u8>, Address), LdastaError> {
        self.result = Vec::with_capacity(items.len() * 3);
        self.pc = sa;
        let mut effective_sa = sa;
        if self.verbose {
            println!("\npass = {pass}");
        }
        for item in items.iter() {
            self.values.set_label("*", self.pc);
            match item {
                Item::Comment => (),
                Item::BeginScope => {
                    let id = self.next_scope_id;
                    self.next_scope_id += 1;
                    self.scope_stack.push(id);
                }
                Item::EndScope => {
                    if self.scope_stack.pop().is_none() {
                        return Err(LdastaError::UnexpectedScopeClose);
                    }
                }
                Item::Label { v } => {
                    let (canonical, _k) = resolve_scope_path(&self.scope_stack, v)?;
                    if self.verbose {
                        println!("{pc:04x}: {canonical}", pc = self.pc);
                    }
                    self.values.set_label(&canonical, self.pc);
                }
                Item::Dsw { v } => {
                    if self.verbose {
                        println!("{:04x}: .dsw, {} words:", self.pc, &v.len());
                    }
                    for e in v.iter() {
                        self.values.set_label("*", self.pc);
                        let w = self.eval_expr(e, pass)?.unwrap_or(0);
                        if self.verbose {
                            println!("    0x{:04x}", w);
                        }
                        self.result.extend(pack16(w));
                        self.pc += 2;
                    }
                }
                Item::Byte { values } => {
                    if self.verbose {
                        println!("{:04x}: .byt, {} bytes:", self.pc, values.len());
                    }
                    for e in values.iter() {
                        self.values.set_label("*", self.pc);
                        let val = self.eval_expr(e, pass)?.unwrap_or(0);
                        if pass == 2 && val > 0xff {
                            return Err(LdastaError::ByteOutOfRange {
                                pc: self.pc,
                                value: val,
                            });
                        }
                        if self.verbose {
                            println!("    0x{:02x}", val);
                        }
                        self.emit(val as u8);
                    }
                }
                Item::Res { count, fill } => {
                    let count_val = self.eval_expr(count, pass)?.unwrap_or(0);
                    let fill_val = match fill {
                        Some(f) => {
                            let v = self.eval_expr(f, pass)?.unwrap_or(0);
                            if pass == 2 && v > 0xff {
                                return Err(LdastaError::ByteOutOfRange {
                                    pc: self.pc,
                                    value: v,
                                });
                            }
                            v as u8
                        }
                        None => 0u8,
                    };
                    if self.verbose {
                        println!(
                            "{:04x}: .res count={}, fill=0x{:02x}",
                            self.pc, count_val, fill_val
                        );
                    }
                    for _ in 0..count_val {
                        self.emit(fill_val);
                    }
                }
                Item::Org { addr } => {
                    if let Some(target) = self.eval_expr(addr, pass)? {
                        if self.verbose {
                            println!("{:04x}: .org target=0x{:04x}", self.pc, target);
                        }
                        if self.result.is_empty() && self.pc == sa {
                            effective_sa = target;
                            self.pc = target;
                            self.values.set_label("*", self.pc);
                        } else if target < self.pc {
                            if pass == 2 {
                                return Err(LdastaError::OriginBackwards {
                                    pc: self.pc,
                                    target,
                                });
                            }
                        } else {
                            while self.pc < target {
                                self.emit(0);
                            }
                        }
                    }
                }
                Item::Align { boundary, fill } => {
                    if let Some(boundary_val) = self.eval_expr(boundary, pass)? {
                        if boundary_val == 0 {
                            if pass == 2 {
                                return Err(LdastaError::InvalidAlignment {
                                    pc: self.pc,
                                    boundary: boundary_val,
                                });
                            }
                        } else {
                            let fill_val = match fill {
                                Some(f) => {
                                    let v = self.eval_expr(f, pass)?.unwrap_or(0);
                                    if pass == 2 && v > 0xff {
                                        return Err(LdastaError::ByteOutOfRange {
                                            pc: self.pc,
                                            value: v,
                                        });
                                    }
                                    v as u8
                                }
                                None => 0u8,
                            };
                            let pad = (boundary_val - (self.pc % boundary_val)) % boundary_val;
                            if self.verbose {
                                println!(
                                    "{:04x}: .align boundary={}, fill=0x{:02x}, pad={}",
                                    self.pc, boundary_val, fill_val, pad
                                );
                            }
                            for _ in 0..pad {
                                self.emit(fill_val);
                            }
                        }
                    }
                }
                Item::Assert { lhs, op, rhs, msg } => {
                    if pass == 2 {
                        let l_val = self.eval_expr_in_scope(lhs)?;
                        let r_val = self.eval_expr_in_scope(rhs)?;
                        if !op.eval(l_val, r_val) {
                            let error_msg = msg.clone().unwrap_or_else(|| {
                                format!(
                                    "Assertion failed: {} {} {}",
                                    l_val,
                                    op.as_str(),
                                    r_val
                                )
                            });
                            return Err(LdastaError::AssertionFailed {
                                pc: self.pc,
                                msg: error_msg,
                            });
                        }
                    }
                }
                Item::DataTable { l } => {
                    let v = l.to_string();
                    let data = self.data_tables.get(&v).unwrap();
                    if self.verbose {
                        println!("{:04x}: including {} ({} bytes)", self.pc, &v, data.len());
                    }
                    self.result.extend_from_slice(&data);
                    self.pc += data.len();
                }
                Item::Assignment { l, e } => {
                    let (canonical, _k) = resolve_scope_path(&self.scope_stack, l)?;
                    if let Some(v) = self.eval_expr(e, pass)? {
                        if self.verbose {
                            println!("assignment: {canonical} ={e:?} = ${v:04x}");
                        }
                        self.values.set_label(&canonical, v);
                    }
                }
                Item::Instruction { i } => {
                    self.assemble_instruction(i, pass)?;
                }
            }
        }
        if !self.scope_stack.is_empty() {
            return Err(LdastaError::UnclosedScope);
        }
        Ok((std::mem::take(&mut self.result), effective_sa))
    }

    pub fn assemble(&mut self, sa: Address, items: &Vec<Item>) -> Result<DataChunk, LdastaError> {
        const MAX_SIZING_PASSES: usize = 16;

        self.declared_symbols.clear();
        self.defined_labels.clear();
        self.reset_scopes();
        self.prescan_items(items)?;

        self.reset_scopes();
        let (first_res, first_sa) = self.assemble_items_pass_with_effective_sa(sa, items, 0)?;
        let mut prev_len = first_res.len();
        let mut prev_sa = first_sa;
        let mut prev_labels = self.values.labels.clone();

        let mut converged = false;
        for _ in 0..MAX_SIZING_PASSES {
            self.reset_scopes();
            let (res, eff_sa) = self.assemble_items_pass_with_effective_sa(sa, items, 1)?;
            if res.len() == prev_len && eff_sa == prev_sa && self.values.labels == prev_labels {
                converged = true;
                break;
            }
            prev_len = res.len();
            prev_sa = eff_sa;
            prev_labels = self.values.labels.clone();
        }

        if !converged {
            return Err(LdastaError::LayoutDidNotConverge {
                max_passes: MAX_SIZING_PASSES,
            });
        }

        self.reset_scopes();
        let (res, effective_sa) = self.assemble_items_pass_with_effective_sa(sa, items, 2)?;
        self.result = res;
        let mut dc = DataChunk::new(&self.result, effective_sa);
        dc.symbols = self.values.clone();
        Ok(dc)
    }
}
pub fn preprocess_and_parse(src: &str, defines: &SymbolTable) -> Vec<Item> {
    let mut active = vec![true];
    let lines = src
        .lines()
        .filter(|x| {
            if x.find(".ifdef") != None {
                let sym = x.split_whitespace().skip(1).next().unwrap();
                active.push(defines.labels.contains_key(sym));
                false
            } else if x.find(".if") != None {
                let sym = x.split_whitespace().skip(1).next().unwrap();
                active.push(*defines.get(sym).unwrap_or(&0) > 0);
                false
            } else if x.find(".else") != None {
                let was = active.pop().unwrap();
                active.push(!was);
                false
            } else if x.find(".endif") != None {
                active.pop();
                false
            } else {
                *active.last().unwrap()
            }
        })
        .map(|x| x)
        .collect::<Vec<&str>>();
    parse_lines(lines.iter().map(|x| *x))
}
