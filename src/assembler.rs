pub mod builder;
pub mod layout;
pub mod parser;

use crate::opcodes::{AddressingMode, Operation, build_opcode_table};
use crate::utils::{DataChunk, pack16};
use crate::{
    Address, AsmKind, AsmNode, Inclusions, Instruction, LdastaError, LdastaErrorKind, Operand,
    SourceLoc, SymbolTable, WidthHint,
};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

pub use builder::CodeBuilder;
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
        return Err(LdastaError::new(LdastaErrorKind::ScopeUnderflow {
            symbol: raw_ident.to_string(),
            levels: k,
            depth: stack.len(),
        }));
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

    pub(crate) fn prescan_items(&mut self, items: &[AsmNode]) -> Result<(), LdastaError> {
        let mut scope_locs: Vec<Option<SourceLoc>> = Vec::new();
        for node in items.iter() {
            let res: Result<(), LdastaError> = match &node.kind {
                AsmKind::BeginScope => {
                    let id = self.next_scope_id;
                    self.next_scope_id += 1;
                    self.scope_stack.push(id);
                    scope_locs.push(node.loc.clone());
                    Ok(())
                }
                AsmKind::EndScope => {
                    if self.scope_stack.pop().is_none() {
                        Err(LdastaError::new(LdastaErrorKind::UnexpectedScopeClose))
                    } else {
                        scope_locs.pop();
                        Ok(())
                    }
                }
                AsmKind::Label { v } => (|| {
                    let (canonical, _k) = resolve_scope_path(&self.scope_stack, v)?;
                    if !self.defined_labels.insert(canonical.clone()) {
                        let base_name = v.trim_start_matches('@').to_string();
                        return Err(LdastaError::new(LdastaErrorKind::DuplicateLabel {
                            name: base_name,
                        }));
                    }
                    self.declared_symbols.insert(canonical);
                    Ok(())
                })(),
                AsmKind::Assignment { l, .. } => (|| {
                    let (canonical, _k) = resolve_scope_path(&self.scope_stack, l)?;
                    self.declared_symbols.insert(canonical);
                    Ok(())
                })(),
                _ => Ok(()),
            };
            res.map_err(|e| e.with_loc_opt(node.loc.clone()))?;
        }
        if !self.scope_stack.is_empty() {
            let loc = scope_locs.pop().flatten();
            return Err(LdastaError::new(LdastaErrorKind::UnclosedScope).with_loc_opt(loc));
        }
        Ok(())
    }

    fn resolve_identifier(&self, raw_ident: &str) -> Result<Address, LdastaError> {
        if raw_ident == "*" {
            return self
                .values
                .get("*")
                .copied()
                .ok_or_else(|| LdastaError::new(LdastaErrorKind::LabelNotFound("*".to_string())));
        }

        let (target_canonical, k) = resolve_scope_path(&self.scope_stack, raw_ident)?;
        if k >= 1 {
            return self.values.get(&target_canonical).copied().ok_or_else(|| {
                LdastaError::new(LdastaErrorKind::LabelNotFound(raw_ident.to_string()))
            });
        }

        for depth in (0..=self.scope_stack.len()).rev() {
            let candidate = format_scoped_name(&self.scope_stack[..depth], raw_ident);
            if self.declared_symbols.contains(&candidate)
                || self.values.labels.contains_key(&candidate)
            {
                return self.values.get(&candidate).copied().ok_or_else(|| {
                    LdastaError::new(LdastaErrorKind::LabelNotFound(raw_ident.to_string()))
                });
            }
        }

        Err(LdastaError::new(LdastaErrorKind::LabelNotFound(
            raw_ident.to_string(),
        )))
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
            Err(err) if matches!(err.kind, LdastaErrorKind::LabelNotFound(_)) && pass < 2 => {
                Ok(None)
            }
            Err(err) if matches!(err.kind, LdastaErrorKind::DivisionByZero) && pass < 2 => {
                Ok(None)
            }
            Err(err) => Err(err),
        }
    }
    fn assemble_instruction(&mut self, i: &Instruction, pass: usize) -> Result<(), LdastaError> {
        let Instruction {
            operation,
            operand,
            width,
        } = i;
        let spc = self.pc;
        let final_pass = pass == 2;

        if *operand == Operand::Implicit {
            if *width != WidthHint::Auto {
                return Err(LdastaError::new(LdastaErrorKind::InvalidAddressingMode));
            }
            if let Some(&opcode) = self.opcode_table.get(&(*operation, AddressingMode::IMP)) {
                self.emit(opcode);
            } else {
                return Err(LdastaError::new(LdastaErrorKind::InvalidAddressingMode));
            }
        } else {
            let (e, opz, opa) = match operand {
                Operand::Implicit => unreachable!(),
                Operand::Immediate { e } => (e, AddressingMode::IMM, AddressingMode::INVALID),
                Operand::Absolute { e } => (e, AddressingMode::AZP, AddressingMode::ABS),
                Operand::AbsoluteCommaX { e } => (e, AddressingMode::ZPX, AddressingMode::ABX),
                Operand::AbsoluteCommaY { e } => (e, AddressingMode::ZPY, AddressingMode::ABY),
                Operand::IndirectIndexed { e } => (e, AddressingMode::IZY, AddressingMode::INVALID),
                Operand::IndexedIndirect { e } => (e, AddressingMode::IZX, AddressingMode::INVALID),
                Operand::Indirect { e } => (e, AddressingMode::INVALID, AddressingMode::IND),
            };

            let allows_width_hint = matches!(
                operand,
                Operand::Absolute { .. }
                    | Operand::AbsoluteCommaX { .. }
                    | Operand::AbsoluteCommaY { .. }
            );

            if !allows_width_hint && *width != WidthHint::Auto {
                return Err(LdastaError::new(LdastaErrorKind::InvalidAddressingMode));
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
                                    return Err(LdastaError::new(LdastaErrorKind::ByteOutOfRange {
                                        pc: spc,
                                        value: v,
                                    }));
                                }
                                v
                            }
                            None => 0,
                        };
                        self.emit(opcode);
                        self.emit((v & 0xff) as u8);
                    } else {
                        return Err(LdastaError::new(LdastaErrorKind::InvalidAddressingMode));
                    }
                }
                WidthHint::Word => {
                    if let Some(&opcode) = absop {
                        let v = val.unwrap_or(0);
                        self.emit(opcode);
                        self.emit((v & 0xff) as u8);
                        self.emit(((v >> 8) & 0xff) as u8);
                    } else {
                        return Err(LdastaError::new(LdastaErrorKind::InvalidAddressingMode));
                    }
                }
                WidthHint::Auto => {
                    if let Some(&opcode) = rlop {
                        self.emit(opcode);
                        if let Some(v) = val {
                            let delta = v as i32 - self.pc as i32 - 1;
                            if final_pass && (delta < -128 || delta > 127) {
                                return Err(LdastaError::new(LdastaErrorKind::BranchOutOfRange {
                                    pc: self.pc,
                                    delta,
                                }));
                            }
                            self.emit((delta & 0xff) as u8);
                        } else {
                            self.emit(0);
                        }
                    } else if let Some(v) = val {
                        if opz == AddressingMode::IMM && final_pass && v > 0xff {
                            return Err(LdastaError::new(LdastaErrorKind::ByteOutOfRange {
                                pc: spc,
                                value: v,
                            }));
                        } else if v < 256 && zpop.is_some() {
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
                            return Err(LdastaError::new(LdastaErrorKind::InvalidAddressingMode));
                        }
                    } else if let Some(&opcode) = absop {
                        self.emit(opcode);
                        self.emit(0);
                        self.emit(0);
                    } else if let Some(&opcode) = zpop {
                        self.emit(opcode);
                        self.emit(0);
                    } else {
                        return Err(LdastaError::new(LdastaErrorKind::InvalidAddressingMode));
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
        items: &[AsmNode],
        pass: usize,
    ) -> Result<Vec<u8>, LdastaError> {
        let (res, _) = self.assemble_items_pass_with_effective_sa(sa, items, pass)?;
        Ok(res)
    }

    pub(crate) fn assemble_items_pass_with_effective_sa(
        &mut self,
        sa: Address,
        items: &[AsmNode],
        pass: usize,
    ) -> Result<(Vec<u8>, Address), LdastaError> {
        self.result = Vec::with_capacity(items.len() * 3);
        self.pc = sa;
        let mut effective_sa = sa;
        if self.verbose {
            println!("\npass = {pass}");
        }
        let mut scope_locs: Vec<Option<SourceLoc>> = Vec::new();
        for node in items.iter() {
            self.values.set_label("*", self.pc);
            let res: Result<(), LdastaError> = (|| match &node.kind {
                AsmKind::Comment => Ok(()),
                AsmKind::BeginScope => {
                    let id = self.next_scope_id;
                    self.next_scope_id += 1;
                    self.scope_stack.push(id);
                    scope_locs.push(node.loc.clone());
                    Ok(())
                }
                AsmKind::EndScope => {
                    if self.scope_stack.pop().is_none() {
                        return Err(LdastaError::new(LdastaErrorKind::UnexpectedScopeClose));
                    }
                    scope_locs.pop();
                    Ok(())
                }
                AsmKind::Label { v } => {
                    let (canonical, _k) = resolve_scope_path(&self.scope_stack, v)?;
                    if self.verbose {
                        println!("{pc:04x}: {canonical}", pc = self.pc);
                    }
                    self.values.set_label(&canonical, self.pc);
                    Ok(())
                }
                AsmKind::Dsw { v } => {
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
                    Ok(())
                }
                AsmKind::Byte { values } => {
                    if self.verbose {
                        println!("{:04x}: .byt, {} bytes:", self.pc, values.len());
                    }
                    for e in values.iter() {
                        self.values.set_label("*", self.pc);
                        let val = self.eval_expr(e, pass)?.unwrap_or(0);
                        if pass == 2 && val > 0xff {
                            return Err(LdastaError::new(LdastaErrorKind::ByteOutOfRange {
                                pc: self.pc,
                                value: val,
                            }));
                        }
                        if self.verbose {
                            println!("    0x{:02x}", val);
                        }
                        self.emit(val as u8);
                    }
                    Ok(())
                }
                AsmKind::Res { count, fill } => {
                    let count_val = self.eval_expr(count, pass)?.unwrap_or(0);
                    let fill_val = match fill {
                        Some(f) => {
                            let v = self.eval_expr(f, pass)?.unwrap_or(0);
                            if pass == 2 && v > 0xff {
                                return Err(LdastaError::new(LdastaErrorKind::ByteOutOfRange {
                                    pc: self.pc,
                                    value: v,
                                }));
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
                    Ok(())
                }
                AsmKind::Org { addr } => {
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
                                return Err(LdastaError::new(LdastaErrorKind::OriginBackwards {
                                    pc: self.pc,
                                    target,
                                }));
                            }
                        } else {
                            while self.pc < target {
                                self.emit(0);
                            }
                        }
                    }
                    Ok(())
                }
                AsmKind::Align { boundary, fill } => {
                    if let Some(boundary_val) = self.eval_expr(boundary, pass)? {
                        if boundary_val == 0 {
                            if pass == 2 {
                                return Err(LdastaError::new(LdastaErrorKind::InvalidAlignment {
                                    pc: self.pc,
                                    boundary: boundary_val,
                                }));
                            }
                        } else {
                            let fill_val = match fill {
                                Some(f) => {
                                    let v = self.eval_expr(f, pass)?.unwrap_or(0);
                                    if pass == 2 && v > 0xff {
                                        return Err(LdastaError::new(
                                            LdastaErrorKind::ByteOutOfRange {
                                                pc: self.pc,
                                                value: v,
                                            },
                                        ));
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
                    Ok(())
                }
                AsmKind::Assert { lhs, op, rhs, msg } => {
                    if pass == 2 {
                        let l_val = self.eval_expr_in_scope(lhs)?;
                        let r_val = self.eval_expr_in_scope(rhs)?;
                        if !op.eval(l_val, r_val) {
                            let error_msg = msg.clone().unwrap_or_else(|| {
                                format!("Assertion failed: {} {} {}", l_val, op.as_str(), r_val)
                            });
                            return Err(LdastaError::new(LdastaErrorKind::AssertionFailed {
                                pc: self.pc,
                                msg: error_msg,
                            }));
                        }
                    }
                    Ok(())
                }
                AsmKind::DataTable { l } => {
                    let v = l.to_string();
                    let data = self.data_tables.get(&v).ok_or_else(|| {
                        LdastaError::new(LdastaErrorKind::TableNotFound { name: v.clone() })
                    })?;
                    if self.verbose {
                        println!("{:04x}: including {} ({} bytes)", self.pc, &v, data.len());
                    }
                    self.result.extend_from_slice(data);
                    self.pc += data.len();
                    Ok(())
                }
                AsmKind::Assignment { l, e } => {
                    let (canonical, _k) = resolve_scope_path(&self.scope_stack, l)?;
                    if let Some(v) = self.eval_expr(e, pass)? {
                        if self.verbose {
                            println!("assignment: {canonical} ={e:?} = ${v:04x}");
                        }
                        self.values.set_label(&canonical, v);
                    }
                    Ok(())
                }
                AsmKind::Instruction { i } => self.assemble_instruction(i, pass),
            })();
            res.map_err(|e| e.with_loc_opt(node.loc.clone()))?;
        }
        if !self.scope_stack.is_empty() {
            let loc = scope_locs.pop().flatten();
            return Err(LdastaError::new(LdastaErrorKind::UnclosedScope).with_loc_opt(loc));
        }
        Ok((std::mem::take(&mut self.result), effective_sa))
    }

    pub fn assemble(&mut self, sa: Address, items: &[AsmNode]) -> Result<DataChunk, LdastaError> {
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
            return Err(LdastaError::new(LdastaErrorKind::LayoutDidNotConverge {
                max_passes: MAX_SIZING_PASSES,
            }));
        }

        self.reset_scopes();
        let (res, effective_sa) = self.assemble_items_pass_with_effective_sa(sa, items, 2)?;
        self.result = res;
        let mut dc = DataChunk::new(&self.result, effective_sa);
        dc.symbols = self.values.clone();
        Ok(dc)
    }
}

struct CondFrame {
    parent_active: bool,
    cond: bool,
    seen_else: bool,
    loc: SourceLoc,
}

pub fn preprocess_and_parse_with_origin(
    origin: impl Into<Arc<str>>,
    src: &str,
    defines: &SymbolTable,
) -> Result<Vec<AsmNode>, LdastaError> {
    let origin_arc: Arc<str> = origin.into();
    let mut stack: Vec<CondFrame> = Vec::new();
    let mut active_lines: Vec<(u32, &str)> = Vec::new();

    for (line_idx, line_str) in src.lines().enumerate() {
        let line_num = (line_idx + 1) as u32;
        let code = line_str.split(';').next().unwrap_or("").trim();
        let parent_active = stack.last().map_or(true, |f| f.parent_active && f.cond);

        let mut parts = code.split_whitespace();
        match parts.next() {
            Some(dir @ ("#if" | "#ifdef" | "#ifndef")) => {
                let loc = SourceLoc {
                    origin: origin_arc.clone(),
                    line: line_num,
                    snippet: Arc::from(line_str),
                };
                let sym = parts.next().ok_or_else(|| {
                    LdastaError::new(LdastaErrorKind::PreprocessorError {
                        message: format!("Missing symbol name for {}", dir),
                    })
                    .with_loc(loc.clone())
                })?;
                if let Some(extra) = parts.next() {
                    return Err(LdastaError::new(LdastaErrorKind::PreprocessorError {
                        message: format!("Unexpected token '{}' after {} {}", extra, dir, sym),
                    })
                    .with_loc(loc));
                }
                let cond = match dir {
                    "#ifdef" => defines.labels.contains_key(sym),
                    "#ifndef" => !defines.labels.contains_key(sym),
                    "#if" => *defines.get(sym).unwrap_or(&0) > 0,
                    _ => unreachable!(),
                };
                stack.push(CondFrame {
                    parent_active,
                    cond,
                    seen_else: false,
                    loc,
                });
            }
            Some("#else") => {
                let loc = SourceLoc {
                    origin: origin_arc.clone(),
                    line: line_num,
                    snippet: Arc::from(line_str),
                };
                if let Some(extra) = parts.next() {
                    return Err(LdastaError::new(LdastaErrorKind::PreprocessorError {
                        message: format!("Unexpected token '{}' after #else", extra),
                    })
                    .with_loc(loc));
                }
                let frame = stack.last_mut().ok_or_else(|| {
                    LdastaError::new(LdastaErrorKind::PreprocessorError {
                        message: "Unmatched #else directive".to_string(),
                    })
                    .with_loc(loc.clone())
                })?;
                if frame.seen_else {
                    return Err(LdastaError::new(LdastaErrorKind::PreprocessorError {
                        message: "Duplicate #else directive in conditional block".to_string(),
                    })
                    .with_loc(loc));
                }
                frame.seen_else = true;
                frame.cond = !frame.cond;
            }
            Some("#endif") => {
                let loc = SourceLoc {
                    origin: origin_arc.clone(),
                    line: line_num,
                    snippet: Arc::from(line_str),
                };
                if let Some(extra) = parts.next() {
                    return Err(LdastaError::new(LdastaErrorKind::PreprocessorError {
                        message: format!("Unexpected token '{}' after #endif", extra),
                    })
                    .with_loc(loc));
                }
                if stack.pop().is_none() {
                    return Err(LdastaError::new(LdastaErrorKind::PreprocessorError {
                        message: "Unmatched #endif directive".to_string(),
                    })
                    .with_loc(loc));
                }
            }
            Some(tok) if tok.starts_with('#') => {
                let loc = SourceLoc {
                    origin: origin_arc.clone(),
                    line: line_num,
                    snippet: Arc::from(line_str),
                };
                return Err(LdastaError::new(LdastaErrorKind::PreprocessorError {
                    message: format!("Unknown preprocessor directive '{}'", tok),
                })
                .with_loc(loc));
            }
            _ => {
                if parent_active {
                    active_lines.push((line_num, line_str));
                }
            }
        }
    }

    if let Some(unclosed) = stack.pop() {
        return Err(LdastaError::new(LdastaErrorKind::PreprocessorError {
            message: "Unclosed conditional directive block at end of input".to_string(),
        })
        .with_loc(unclosed.loc));
    }

    parser::parse_located_lines(origin_arc, active_lines)
}

pub fn preprocess_and_parse(
    src: &str,
    defines: &SymbolTable,
) -> Result<Vec<AsmNode>, LdastaError> {
    preprocess_and_parse_with_origin("<input>", src, defines)
}
