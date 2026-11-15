pub mod parser;

use crate::opcodes::{AddressingMode, Operation, build_opcode_table};
use crate::utils::{DataChunk, pack16};
use crate::{Address, Inclusions, Instruction, Item, LdastaError, Operand, SymbolTable};
use std::collections::HashMap;

pub use parser::parse_lines;

pub struct Assembler {
    pc: Address,
    values: SymbolTable,
    data_tables: HashMap<String, Vec<u8>>,
    result: Vec<u8>,
    opcode_table: HashMap<(Operation, AddressingMode), u8>,
    verbose: bool,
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
        }
    }
    fn emit(&mut self, v: u8) {
        self.result.push(v);
        self.pc += 1;
    }
    fn assemble_instruction(
        &mut self,
        i: &Instruction,
        first_pass: bool,
    ) -> Result<(), LdastaError> {
        let Instruction { operation, operand } = i;
        let spc = self.pc;

        if *operand == Operand::Implicit {
            if let Some(&opcode) = self.opcode_table.get(&(*operation, AddressingMode::IMP)) {
                self.emit(opcode);
            } else {
                return Err(LdastaError::InvalidAddressingMode);
            }
        } else {
            let (e, thresh, opz, opa) = match operand {
                Operand::Implicit => unreachable!(),
                Operand::Immediate { e } => (e, 256, AddressingMode::IMM, AddressingMode::INVALID),
                Operand::Absolute { e } => (e, 256, AddressingMode::AZP, AddressingMode::ABS),
                Operand::AbsoluteCommaX { e } => (e, 256, AddressingMode::ZPX, AddressingMode::ABX),
                Operand::AbsoluteCommaY { e } => (e, 256, AddressingMode::ZPY, AddressingMode::ABY),
                Operand::IndirectIndexed { e } => {
                    (e, 256, AddressingMode::IZY, AddressingMode::INVALID)
                }
                Operand::IndexedIndirect { e } => {
                    (e, 256, AddressingMode::IZX, AddressingMode::INVALID)
                }
                Operand::Indirect { e } => {
                    (e, 0, AddressingMode::INVALID, AddressingMode::IND)
                }
            };

            let v = e.evaluate_with(&self.values)?;
            let is_abs = matches!(operand, Operand::Absolute { .. });
            let rlop = if is_abs {
                self.opcode_table.get(&(*operation, AddressingMode::REL))
            } else {
                None
            };
            let zpop = self.opcode_table.get(&(*operation, opz));
            if let Some(&opcode) = rlop {
                self.emit(opcode);
                let delta = v as i32 - self.pc as i32 - 1;
                if (!first_pass) && (delta < -128 || delta > 127) {
                    return Err(LdastaError::BranchOutOfRange {
                        pc: self.pc,
                        delta: delta,
                    });
                }
                self.emit((delta & 0xff) as u8);
            } else if v < thresh && None != zpop {
                let opcode = *zpop.unwrap();
                self.emit(opcode);
                self.emit(v as u8);
            } else if let Some(&opcode) = self.opcode_table.get(&(*operation, opa)) {
                self.emit(opcode);
                self.emit((v & 0xff) as u8);
                self.emit((v >> 8) as u8);
            } else {
                return Err(LdastaError::InvalidAddressingMode);
            };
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

    pub fn assemble(&mut self, sa: Address, items: &Vec<Item>) -> Result<DataChunk, LdastaError> {
        let mut label_address_changed = false;
        let mut effective_sa = sa;
        for pass in 0..=2 {
            self.result = Vec::<u8>::with_capacity(items.len() * 3);
            self.pc = sa;
            effective_sa = sa;
            if self.verbose {
                println!("\npass = {pass}");
            }
            label_address_changed = false;
            for item in items.iter() {
                self.values.set_label("*", self.pc);
                match item {
                    Item::Comment => (),
                    Item::Label { v } => {
                        let v = v.to_string();
                        if self.verbose {
                            println!("{pc:04x}: {v}", pc = self.pc);
                        }
                        label_address_changed = label_address_changed
                            || ((pass > 0) && self.values.labels.get(&v) != Some(&self.pc));
                        self.values.set_label(&v, self.pc);
                    }
                    Item::Dsw { v } => {
                        if self.verbose {
                            println!("{:04x}: .dsw, {} words:", self.pc, &v.len());
                        }
                        for e in v.iter() {
                            self.values.set_label("*", self.pc);
                            let w = e.evaluate_with(&self.values)?;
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
                            let val = e.evaluate_with(&self.values)?;
                            if val > 0xff {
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
                        let count_val = count.evaluate_with(&self.values)?;
                        let fill_val = match fill {
                            Some(f) => {
                                let v = f.evaluate_with(&self.values)?;
                                if v > 0xff {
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
                        let target = addr.evaluate_with(&self.values)?;
                        if self.verbose {
                            println!("{:04x}: .org target=0x{:04x}", self.pc, target);
                        }
                        if self.result.is_empty() && self.pc == sa {
                            effective_sa = target;
                            self.pc = target;
                            self.values.set_label("*", self.pc);
                        } else if target < self.pc {
                            return Err(LdastaError::OriginBackwards {
                                pc: self.pc,
                                target,
                            });
                        } else {
                            while self.pc < target {
                                self.emit(0);
                            }
                        }
                    }
                    Item::Align { boundary, fill } => {
                        let boundary_val = boundary.evaluate_with(&self.values)?;
                        if boundary_val == 0 {
                            return Err(LdastaError::InvalidAlignment {
                                pc: self.pc,
                                boundary: boundary_val,
                            });
                        }
                        let fill_val = match fill {
                            Some(f) => {
                                let v = f.evaluate_with(&self.values)?;
                                if v > 0xff {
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
                    Item::Assert { lhs, op, rhs, msg } => {
                        if pass == 2 {
                            let l_val = lhs.evaluate_with(&self.values)?;
                            let r_val = rhs.evaluate_with(&self.values)?;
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
                        let l = l.to_string();
                        let v = e.evaluate_with(&self.values)?;
                        label_address_changed = label_address_changed
                            || ((pass > 0) && self.values.labels.get(&l) != Some(&v));
                        if self.verbose {
                            println!("assignment: {l} ={e:?} = ${v:04x}");
                        }
                        self.values.set_label(&l, v);
                    }
                    Item::Instruction { i } => {
                        self.assemble_instruction(&i, pass == 0)?;
                    }
                }
            }
        }
        assert!(!label_address_changed);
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
