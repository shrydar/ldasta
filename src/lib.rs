//! An opinionated, high-performance NMOS 6502 assembly and emulation toolkit.
//!
//! For full syntax, directives, and macro documentation, see the
//! [Assembler Manual](https://github.com/shrydar/ldasta/blob/main/docs/assembler-manual.md).
//!
//! ## Quick Start
//! ```no_run
//! use ldasta::{asm, sysline, DataChunk};
//! use ldasta::emu::Emu;
//! use ldasta::utils::write_prg;
//!
//! fn main() -> Result<(), Box<dyn std::error::Error>> {
//!     // Assemble a routine starting at $080d (2061)
//!     let code = asm!(
//!         0x080d,
//!         r#"
//!             lda #$00
//!             sta $d020    ; black border
//!             sta $d021    ; black background
//!             rts
//!         "#,
//!     )?;
//!
//!     // Run the assembled routine in the CPU emulator
//!     let mut emu = Emu::new();
//!     emu.load(&code);
//!     emu.call(code.addr, 100, &mut ());
//!
//!     // Build a C64 BASIC "SYS 2061" header at $0801 and combine with the code
//!     let prg = DataChunk::concatenate(&sysline(code.addr), &code);
//!     write_prg("hello.prg", &prg)?;
//!     Ok(())
//! }
//! ```

/// Helper macro to assemble small code blocks inline.
///
/// The values of trailing named arguments are passed as symbols
/// to the assembler's `SymbolTable`
///
/// # Examples
/// ```
/// # use ldasta::asm;
/// let chunk = asm!(0x080d, "rts").unwrap();
/// let dynamic = asm!(0x080d, "lda #val\n rts", val = 23).unwrap();
/// ```
#[macro_export]
macro_rules! asm {
    // static source, no runtime values
    ($address:expr, $src:expr $(,)?) => {{
        let st = $crate::SymbolTable::new();
        $crate::assembler::preprocess_and_parse_with_origin(
            concat!(file!(), ":", line!()),
            $src,
            &st,
        )
        .and_then(|items| {
            $crate::assembler::Assembler::new()
                .with_values(&st)
                .assemble($address, &items)
        })
    }};

    // static source, runtime values injected into symbol table
    ($address:expr, $src:expr, $($name:ident = $val:expr),+ $(,)?) => {{
        let mut st = $crate::SymbolTable::new();
        $(
            st.set_label(stringify!($name), $val as usize);
        )+
        $crate::assembler::preprocess_and_parse_with_origin(
            concat!(file!(), ":", line!()),
            $src,
            &st,
        )
        .and_then(|items| {
            $crate::assembler::Assembler::new()
                .with_values(&st)
                .assemble($address, &items)
        })
    }};
}

/// Fallible helper macro to preprocess and parse assembly source into
/// `Result<Vec<AsmNode>, LdastaError>` using an empty `SymbolTable`.
///
/// Accepts either a single source expression or `format!`-style arguments.
#[macro_export]
macro_rules! try_parse_asm {
    ($fmt:literal $(, $($arg:tt)*)?) => {
        $crate::assembler::preprocess_and_parse_with_origin(
            concat!(file!(), ":", line!()),
            &format!($fmt $(, $($arg)*)?),
            &$crate::SymbolTable::new(),
        )
    };
    ($src:expr) => {
        $crate::assembler::preprocess_and_parse_with_origin(
            concat!(file!(), ":", line!()),
            $src,
            &$crate::SymbolTable::new(),
        )
    };
}

/// Helper macro to preprocess and parse assembly source into `Vec<AsmNode>`
/// using an empty `SymbolTable`.
///
/// Panics with a diagnostic message if preprocessing or parsing fails.
/// Accepts either a single source expression or `format!`-style arguments.
///
/// # Examples
/// ```
/// # use ldasta::{Assembler, parse_asm};
/// let items = parse_asm!("lda #$42\n rts");
/// let chunk = Assembler::new().assemble(0x080d, &items).unwrap();
/// assert_eq!(chunk.data, vec![0xa9, 0x42, 0x60]);
///
/// let val = 0x23;
/// let formatted = parse_asm!("lda #${:02x}\n rts", val);
/// let chunk2 = Assembler::new().assemble(0x080d, &formatted).unwrap();
/// assert_eq!(chunk2.data, vec![0xa9, 0x23, 0x60]);
///
/// let val = 0x21;
/// let formatted = parse_asm!("lda #${val:02x}\n rts");
/// let chunk2 = Assembler::new().assemble(0x080d, &formatted).unwrap();
/// assert_eq!(chunk2.data, vec![0xa9, 0x21, 0x60]);
/// ```
#[macro_export]
macro_rules! parse_asm {
    ($fmt:literal $(, $($arg:tt)*)?) => {
        $crate::try_parse_asm!($fmt $(, $($arg)*)?)
            .unwrap_or_else(|e| panic!("parse_asm! syntax error at {}:{} -> {}", file!(), line!(), e))
    };
    ($src:expr) => {
        $crate::try_parse_asm!($src)
            .unwrap_or_else(|e| panic!("parse_asm! syntax error at {}:{} -> {}", file!(), line!(), e))
    };
}

pub mod assembler;
pub mod emu;
mod opcodes;
pub mod utils;

#[cfg(test)]
mod tests;

#[cfg(doctest)]
#[doc = include_str!("../docs/assembler-manual.md")]
struct AssemblerManualDoctests;

pub use assembler::parser::{
    AsmKind, AsmNode, CompareOp, Expression, Instruction, Operand, SourceLoc, WidthHint,
};
pub use assembler::{
    Assembler, CodeBuilder, LayoutBuilder, LayoutOutput, SectionInfo, preprocess_and_parse,
    preprocess_and_parse_with_origin,
};
pub use opcodes::Operation;
use std::collections::HashMap;
pub use utils::DataChunk;

pub type Address = usize;

#[derive(Clone, Debug, PartialEq)]
pub struct SymbolTable {
    pub labels: std::collections::HashMap<String, Address>,
}

pub struct Inclusions(pub std::collections::HashMap<String, Vec<u8>>);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LdastaErrorKind {
    SyntaxError {
        message: String,
    },
    PreprocessorError {
        message: String,
    },
    TableNotFound {
        name: String,
    },
    BranchOutOfRange {
        pc: usize,
        delta: i32,
    },
    LabelNotFound(String),
    ParserFailure(String),
    DivisionByZero,
    InvalidAddressingMode,
    ByteOutOfRange {
        pc: Address,
        value: usize,
    },
    OriginBackwards {
        pc: Address,
        target: Address,
    },
    InvalidAlignment {
        pc: Address,
        boundary: usize,
    },
    AssertionFailed {
        pc: Address,
        msg: String,
    },
    DuplicateSection {
        name: String,
    },
    IncompatibleSectionAppend {
        name: String,
    },
    UnknownSection {
        name: String,
    },
    CyclicSectionDependency {
        name: String,
    },
    MissingSectionAddress {
        name: String,
    },
    SectionLoadOverlap {
        first: String,
        second: String,
        addr: Address,
    },
    SectionRunOverlap {
        phase: String,
        first: String,
        second: String,
        addr: Address,
    },
    OrgNotAllowedInSection {
        section: String,
    },
    LayoutDidNotConverge {
        max_passes: usize,
    },
    UnclosedScope,
    UnexpectedScopeClose,
    ScopeUnderflow {
        symbol: String,
        levels: usize,
        depth: usize,
    },
    DuplicateLabel {
        name: String,
    },
    InvalidPrgHeader {
        len: usize,
    },
}

impl std::fmt::Display for LdastaErrorKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::SyntaxError { message } => write!(f, "Syntax error: {}", message),
            Self::PreprocessorError { message } => write!(f, "Preprocessor error: {}", message),
            Self::TableNotFound { name } => write!(f, "Data table not found: {}", name),
            Self::BranchOutOfRange { pc, delta } => write!(
                f,
                "Relative branch out of range at ${:04X} (delta: {})",
                pc, delta
            ),
            Self::LabelNotFound(name) => write!(f, "Symbol not found: {}", name),
            Self::ParserFailure(msg) => write!(f, "Assembly parsing failed: {}", msg),
            Self::DivisionByZero => write!(f, "Division or modulo by zero in expression"),
            Self::InvalidAddressingMode => write!(f, "Invalid addressing mode for instruction"),
            Self::ByteOutOfRange { pc, value } => write!(
                f,
                "Byte value out of range (0-255) at ${:04X}: {}",
                pc, value
            ),
            Self::OriginBackwards { pc, target } => write!(
                f,
                "Origin cannot move backwards from ${:04X} to ${:04X}",
                pc, target
            ),
            Self::InvalidAlignment { pc, boundary } => {
                write!(f, "Invalid alignment boundary {} at ${:04X}", boundary, pc)
            }
            Self::AssertionFailed { pc, msg } => {
                write!(f, "Assertion failed at ${:04X}: {}", pc, msg)
            }
            Self::DuplicateSection { name } => {
                write!(f, "Duplicate section definition: {}", name)
            }
            Self::IncompatibleSectionAppend { name } => {
                write!(
                    f,
                    "Cannot append assembly items to non-assembly section: {}",
                    name
                )
            }
            Self::UnknownSection { name } => write!(f, "Unknown section: {}", name),
            Self::CyclicSectionDependency { name } => {
                write!(
                    f,
                    "Cyclic dependency detected in section placement: {}",
                    name
                )
            }
            Self::MissingSectionAddress { name } => {
                write!(f, "Missing section address for section: {}", name)
            }
            Self::SectionLoadOverlap {
                first,
                second,
                addr,
            } => write!(
                f,
                "Section load overlap between '{}' and '{}' at ${:04X}",
                first, second, addr
            ),
            Self::SectionRunOverlap {
                phase,
                first,
                second,
                addr,
            } => write!(
                f,
                "Section run overlap in phase '{}' between '{}' and '{}' at ${:04X}",
                phase, first, second, addr
            ),
            Self::OrgNotAllowedInSection { section } => write!(
                f,
                ".org directive is not allowed inside layout section '{}' (use .run_fixed() or .load_fixed())",
                section
            ),
            Self::LayoutDidNotConverge { max_passes } => write!(
                f,
                "Layout symbol/size resolution did not converge within {} passes",
                max_passes
            ),
            Self::UnclosedScope => write!(f, "Unclosed '.(' scope at end of input"),
            Self::UnexpectedScopeClose => write!(f, "Unexpected '.)' with no matching '.('"),
            Self::ScopeUnderflow {
                symbol,
                levels,
                depth,
            } => write!(
                f,
                "Symbol '{}' traverses {} parent scopes, but current scope depth is {}",
                symbol, levels, depth
            ),
            Self::DuplicateLabel { name } => {
                write!(f, "Duplicate label '{}' in the same scope", name)
            }
            Self::InvalidPrgHeader { len } => {
                write!(
                    f,
                    "PRG data shorter than 2-byte load address header (got {} bytes)",
                    len
                )
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LdastaError {
    pub kind: LdastaErrorKind,
    pub loc: Option<SourceLoc>,
    pub section: Option<String>,
}

impl LdastaError {
    pub fn new(kind: LdastaErrorKind) -> Self {
        Self {
            kind,
            loc: None,
            section: None,
        }
    }

    pub fn with_loc(mut self, loc: SourceLoc) -> Self {
        self.loc = Some(loc);
        self
    }

    pub(crate) fn with_loc_opt(mut self, loc: Option<SourceLoc>) -> Self {
        if self.loc.is_none() {
            self.loc = loc;
        }
        self
    }

    pub fn with_section(mut self, name: impl Into<String>) -> Self {
        if self.section.is_none() {
            self.section = Some(name.into());
        }
        self
    }
}

impl std::fmt::Display for LdastaError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if let Some(ref sec) = self.section {
            write!(f, "[section '{}'] ", sec)?;
        }
        if let Some(ref loc) = self.loc {
            if loc.origin.contains(':') {
                write!(f, "{} (line {}): ", loc.origin, loc.line)?;
            } else {
                write!(f, "{}:{}: ", loc.origin, loc.line)?;
            }
        }
        write!(f, "{}", self.kind)?;
        if let Some(ref loc) = self.loc {
            let trimmed = loc.snippet.trim();
            if !trimmed.is_empty() {
                write!(f, " | {}", trimmed)?;
            }
        }
        Ok(())
    }
}

impl std::error::Error for LdastaError {}

impl Inclusions {
    pub fn new() -> Inclusions {
        Inclusions(HashMap::new())
    }
    pub fn from<const COUNT: usize>(items: [(impl ToString, Vec<u8>); COUNT]) -> Self {
        Self(items.into_iter().fold(HashMap::new(), |mut acc, pair| {
            acc.insert(pair.0.to_string(), pair.1);
            acc
        }))
    }
    pub fn insert<S: ToString>(&mut self, key: S, value: Vec<u8>) {
        self.0.insert(key.to_string(), value);
    }
}

impl SymbolTable {
    pub fn new() -> SymbolTable {
        SymbolTable {
            labels: std::collections::HashMap::new(),
        }
    }
    pub fn set_label(&mut self, label: &str, address: Address) {
        self.labels.insert(label.to_string(), address);
    }
    pub fn get(&self, label: &str) -> Option<&Address> {
        self.labels.get(label)
    }
}

pub fn sysline(sa: Address) -> DataChunk {
    assert!(sa > 999);
    assert!(sa <= 65535);
    let mut res: [u8; 13] = [
        0x0c, 0x08, 0x84, 0x21, 0x9e, 0x30, 0x30, 0x30, 0x30, 0x30, 0x00, 0x00, 0x00,
    ];
    let slice = if sa < 10000 {
        res[0] = 0x0b;
        res[5] += ((sa / 1000) % 10) as u8;
        res[6] += ((sa / 100) % 10) as u8;
        res[7] += ((sa / 10) % 10) as u8;
        res[8] += ((sa / 1) % 10) as u8;
        res[9] = 0;
        &res[..12]
    } else {
        res[5] += ((sa / 10000) % 10) as u8;
        res[6] += ((sa / 1000) % 10) as u8;
        res[7] += ((sa / 100) % 10) as u8;
        res[8] += ((sa / 10) % 10) as u8;
        res[9] += ((sa / 1) % 10) as u8;
        &res[..13]
    };
    DataChunk::new(slice, 0x0801)
}
