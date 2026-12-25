use crate::assembler::parser::{CompareOp, Expression};
use crate::assembler::preprocess_and_parse_with_origin;
use crate::opcodes::Operation;
use crate::utils::DataChunk;
use crate::{Address, AsmKind, AsmNode, Assembler, Instruction, LdastaError, Operand, SourceLoc, SymbolTable};
use std::panic::Location;
use std::sync::Arc;

#[derive(Clone, Debug)]
pub struct CodeBuilder {
    items: Vec<AsmNode>,
    symbols: SymbolTable,
}

impl Default for CodeBuilder {
    fn default() -> Self {
        Self::new()
    }
}

fn caller_loc(caller: &Location<'_>, snippet: &str) -> SourceLoc {
    SourceLoc {
        origin: Arc::from(caller.file()),
        line: caller.line(),
        snippet: Arc::from(snippet),
    }
}

impl CodeBuilder {
    pub fn new() -> Self {
        Self {
            items: Vec::new(),
            symbols: SymbolTable::new(),
        }
    }

    pub fn symbols(&self) -> &SymbolTable {
        &self.symbols
    }

    pub fn symbols_mut(&mut self) -> &mut SymbolTable {
        &mut self.symbols
    }

    pub fn items(&self) -> &[AsmNode] {
        &self.items
    }

    pub fn set_label(&mut self, name: &str, value: Address) {
        self.symbols.set_label(name, value);
    }

    #[track_caller]
    pub fn try_asm(&mut self, code: impl AsRef<str>) -> Result<(), LdastaError> {
        let caller = Location::caller();
        let origin = format!("{}:{}", caller.file(), caller.line());
        let nodes = preprocess_and_parse_with_origin(origin, code.as_ref(), &self.symbols)?;
        self.items.extend(nodes);
        Ok(())
    }

    #[track_caller]
    pub fn asm(&mut self, code: impl AsRef<str>) {
        let caller = Location::caller();
        let origin = format!("{}:{}", caller.file(), caller.line());
        let nodes = preprocess_and_parse_with_origin(origin, code.as_ref(), &self.symbols)
            .unwrap_or_else(|e| {
                panic!(
                    "CodeBuilder::asm syntax error at {}:{} -> {}",
                    caller.file(),
                    caller.line(),
                    e
                )
            });
        self.items.extend(nodes);
    }

    pub fn push(&mut self, node: AsmNode) {
        self.items.push(node);
    }

    fn push_with_loc(&mut self, kind: AsmKind, loc: SourceLoc) {
        self.items.push(AsmNode::new(kind).with_loc(loc));
    }

    #[track_caller]
    pub fn push_kind(&mut self, kind: AsmKind) {
        let loc = caller_loc(Location::caller(), "");
        self.push_with_loc(kind, loc);
    }

    pub fn extend(&mut self, iter: impl IntoIterator<Item = AsmNode>) {
        self.items.extend(iter);
    }

    #[track_caller]
    pub fn label(&mut self, name: impl Into<String>) {
        let loc = caller_loc(Location::caller(), "");
        self.push_with_loc(AsmKind::Label { v: name.into() }, loc);
    }

    #[track_caller]
    pub fn align(&mut self, boundary: impl Into<Expression>) {
        let loc = caller_loc(Location::caller(), "");
        self.push_with_loc(
            AsmKind::Align {
                boundary: boundary.into(),
                fill: None,
            },
            loc,
        );
    }

    #[track_caller]
    pub fn poke(&mut self, addr: impl Into<Expression>, val: impl Into<Expression>) {
        let loc = caller_loc(Location::caller(), "");
        let addr = addr.into();
        let val = val.into();
        self.push_with_loc(
            AsmKind::Instruction {
                i: Instruction::new(Operation::LDA, Operand::Immediate { e: val }),
            },
            loc.clone(),
        );
        self.push_with_loc(
            AsmKind::Instruction {
                i: Instruction::new(Operation::STA, Operand::Absolute { e: addr }),
            },
            loc,
        );
    }

    #[track_caller]
    pub fn doke(&mut self, addr: impl Into<Expression>, val: impl Into<Expression>) {
        let loc = caller_loc(Location::caller(), "");
        let addr = addr.into();
        let val = val.into();
        self.push_with_loc(
            AsmKind::Instruction {
                i: Instruction::new(
                    Operation::LDA,
                    Operand::Immediate {
                        e: Expression::lo_byte(val.clone()),
                    },
                ),
            },
            loc.clone(),
        );
        self.push_with_loc(
            AsmKind::Instruction {
                i: Instruction::new(Operation::STA, Operand::Absolute { e: addr.clone() }),
            },
            loc.clone(),
        );
        self.push_with_loc(
            AsmKind::Instruction {
                i: Instruction::new(
                    Operation::LDA,
                    Operand::Immediate {
                        e: Expression::hi_byte(val),
                    },
                ),
            },
            loc.clone(),
        );
        self.push_with_loc(
            AsmKind::Instruction {
                i: Instruction::new(
                    Operation::STA,
                    Operand::Absolute {
                        e: Expression::sum(addr, Expression::literal(1)),
                    },
                ),
            },
            loc,
        );
    }

    #[track_caller]
    pub fn assert_same_page(&mut self, target: impl Into<Expression>) {
        let loc = caller_loc(Location::caller(), "");
        let target = target.into();
        self.push_with_loc(
            AsmKind::Assert {
                lhs: Expression::hi_byte(target),
                op: CompareOp::Eq,
                rhs: Expression::hi_byte(Expression::identifier("*")),
                msg: Some("target and current PC must be on the same page".to_string()),
            },
            loc,
        );
    }

    pub fn into_parts(self) -> (Vec<AsmNode>, SymbolTable) {
        (self.items, self.symbols)
    }

    pub fn assemble(self, start_addr: Address) -> Result<DataChunk, LdastaError> {
        Assembler::new()
            .with_values(&self.symbols)
            .assemble(start_addr, &self.items)
    }
}
