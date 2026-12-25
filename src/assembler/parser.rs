#![allow(dead_code)]
use crate::Address;
use crate::SymbolTable;
use crate::opcodes::Operation;
use crate::{LdastaError, LdastaErrorKind};
use nom::{
    IResult,
    branch::alt,
    bytes::complete::{tag, take_while},
    character::complete::{
        alpha1, alphanumeric1, char, digit1, hex_digit1, not_line_ending, one_of, space0,
    },
    combinator::{eof, map, map_res, opt, peek, recognize, value},
    multi::{many0, separated_list1},
    sequence::{delimited, pair, preceded, separated_pair, terminated, tuple},
};
use std::num::ParseIntError;
use std::str::FromStr;
use std::sync::Arc;

#[derive(Debug, PartialEq, Clone)]
pub enum Expression {
    Literal {
        v: Address,
    },
    Identifier {
        n: String,
    },
    Sum {
        lhs: Box<Expression>,
        rhs: Box<Expression>,
    },
    Diff {
        lhs: Box<Expression>,
        rhs: Box<Expression>,
    },
    Product {
        lhs: Box<Expression>,
        rhs: Box<Expression>,
    },
    Quotient {
        lhs: Box<Expression>,
        rhs: Box<Expression>,
    },
    Remainder {
        lhs: Box<Expression>,
        rhs: Box<Expression>,
    },
    ShiftLeft {
        lhs: Box<Expression>,
        rhs: Box<Expression>,
    },
    ShiftRight {
        lhs: Box<Expression>,
        rhs: Box<Expression>,
    },
    BitAnd {
        lhs: Box<Expression>,
        rhs: Box<Expression>,
    },
    BitXor {
        lhs: Box<Expression>,
        rhs: Box<Expression>,
    },
    BitOr {
        lhs: Box<Expression>,
        rhs: Box<Expression>,
    },
    LoByte {
        e: Box<Expression>,
    },
    HiByte {
        e: Box<Expression>,
    },
    Neg {
        e: Box<Expression>,
    },
    BitNot {
        e: Box<Expression>,
    },
}

impl Expression {
    pub fn evaluate_with(&self, store: &SymbolTable) -> Result<Address, LdastaError> {
        self.evaluate_with_resolver(&|n| {
            store
                .get(n)
                .copied()
                .ok_or_else(|| LdastaError::new(LdastaErrorKind::LabelNotFound(n.to_string())))
        })
    }

    pub fn evaluate_with_resolver<F>(&self, resolve: &F) -> Result<Address, LdastaError>
    where
        F: Fn(&str) -> Result<Address, LdastaError>,
    {
        match self {
            Self::Literal { v } => Ok(*v),
            Self::Identifier { n } => resolve(n),
            Self::Sum { lhs, rhs } => Ok((lhs.evaluate_with_resolver(resolve)?
                + rhs.evaluate_with_resolver(resolve)?)
                & 0xffff),
            Self::Diff { lhs, rhs } => Ok(lhs
                .evaluate_with_resolver(resolve)?
                .wrapping_sub(rhs.evaluate_with_resolver(resolve)?)
                & 0xffff),
            Self::Product { lhs, rhs } => Ok((lhs
                .evaluate_with_resolver(resolve)?
                .wrapping_mul(rhs.evaluate_with_resolver(resolve)?))
                & 0xffff),
            Self::Quotient { lhs, rhs } => {
                let l = lhs.evaluate_with_resolver(resolve)?;
                let r = rhs.evaluate_with_resolver(resolve)?;
                if r == 0 {
                    return Err(LdastaError::new(LdastaErrorKind::DivisionByZero));
                }
                Ok((l / r) & 0xffff)
            }
            Self::Remainder { lhs, rhs } => {
                let l = lhs.evaluate_with_resolver(resolve)?;
                let r = rhs.evaluate_with_resolver(resolve)?;
                if r == 0 {
                    return Err(LdastaError::new(LdastaErrorKind::DivisionByZero));
                }
                Ok((l % r) & 0xffff)
            }
            Self::ShiftLeft { lhs, rhs } => {
                let l = lhs.evaluate_with_resolver(resolve)?;
                let r = rhs.evaluate_with_resolver(resolve)?;
                if r >= 16 {
                    Ok(0)
                } else {
                    Ok((l << r) & 0xffff)
                }
            }
            Self::ShiftRight { lhs, rhs } => {
                let l = lhs.evaluate_with_resolver(resolve)?;
                let r = rhs.evaluate_with_resolver(resolve)?;
                if r >= 16 {
                    Ok(0)
                } else {
                    Ok((l >> r) & 0xffff)
                }
            }
            Self::BitAnd { lhs, rhs } => Ok((lhs.evaluate_with_resolver(resolve)?
                & rhs.evaluate_with_resolver(resolve)?)
                & 0xffff),
            Self::BitXor { lhs, rhs } => Ok((lhs.evaluate_with_resolver(resolve)?
                ^ rhs.evaluate_with_resolver(resolve)?)
                & 0xffff),
            Self::BitOr { lhs, rhs } => Ok((lhs.evaluate_with_resolver(resolve)?
                | rhs.evaluate_with_resolver(resolve)?)
                & 0xffff),
            Self::LoByte { e } => Ok(e.evaluate_with_resolver(resolve)? & 0xff),
            Self::HiByte { e } => Ok((e.evaluate_with_resolver(resolve)? >> 8) & 0xff),
            Self::Neg { e } => {
                Ok((0usize.wrapping_sub(e.evaluate_with_resolver(resolve)?)) & 0xffff)
            }
            Self::BitNot { e } => Ok((!e.evaluate_with_resolver(resolve)?) & 0xffff),
        }
    }
    pub fn diff(lhs: Expression, rhs: Expression) -> Expression {
        Expression::Diff {
            lhs: Box::new(lhs),
            rhs: Box::new(rhs),
        }
    }
    pub fn sum(lhs: Expression, rhs: Expression) -> Expression {
        Expression::Sum {
            lhs: Box::new(lhs),
            rhs: Box::new(rhs),
        }
    }
    pub fn product(lhs: Expression, rhs: Expression) -> Expression {
        Expression::Product {
            lhs: Box::new(lhs),
            rhs: Box::new(rhs),
        }
    }
    pub fn quotient(lhs: Expression, rhs: Expression) -> Expression {
        Expression::Quotient {
            lhs: Box::new(lhs),
            rhs: Box::new(rhs),
        }
    }
    pub fn remainder(lhs: Expression, rhs: Expression) -> Expression {
        Expression::Remainder {
            lhs: Box::new(lhs),
            rhs: Box::new(rhs),
        }
    }
    pub fn shift_left(lhs: Expression, rhs: Expression) -> Expression {
        Expression::ShiftLeft {
            lhs: Box::new(lhs),
            rhs: Box::new(rhs),
        }
    }
    pub fn shift_right(lhs: Expression, rhs: Expression) -> Expression {
        Expression::ShiftRight {
            lhs: Box::new(lhs),
            rhs: Box::new(rhs),
        }
    }
    pub fn bit_and(lhs: Expression, rhs: Expression) -> Expression {
        Expression::BitAnd {
            lhs: Box::new(lhs),
            rhs: Box::new(rhs),
        }
    }
    pub fn bit_xor(lhs: Expression, rhs: Expression) -> Expression {
        Expression::BitXor {
            lhs: Box::new(lhs),
            rhs: Box::new(rhs),
        }
    }
    pub fn bit_or(lhs: Expression, rhs: Expression) -> Expression {
        Expression::BitOr {
            lhs: Box::new(lhs),
            rhs: Box::new(rhs),
        }
    }
    pub fn literal(v: Address) -> Expression {
        Expression::Literal { v }
    }
    pub fn identifier(n: &str) -> Expression {
        Expression::Identifier { n: n.into() }
    }
    pub fn lo_byte(e: Expression) -> Expression {
        Expression::LoByte { e: Box::new(e) }
    }
    pub fn hi_byte(e: Expression) -> Expression {
        Expression::HiByte { e: Box::new(e) }
    }
    pub fn neg(e: Expression) -> Expression {
        Expression::Neg { e: Box::new(e) }
    }
    pub fn bit_not(e: Expression) -> Expression {
        Expression::BitNot { e: Box::new(e) }
    }
}

fn is_valid_ident_str(s: &str) -> bool {
    if s == "*" {
        return true;
    }
    let rest = s.trim_start_matches('@');
    let mut chars = rest.chars();
    match chars.next() {
        Some(c) if c.is_ascii_alphabetic() || c == '_' => {}
        _ => return false,
    }
    chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

impl From<u8> for Expression {
    fn from(v: u8) -> Self {
        Self::literal(v as Address)
    }
}

impl From<u16> for Expression {
    fn from(v: u16) -> Self {
        Self::literal(v as Address)
    }
}

impl From<usize> for Expression {
    fn from(v: usize) -> Self {
        Self::literal(v)
    }
}

impl From<i32> for Expression {
    fn from(v: i32) -> Self {
        Self::literal((v as isize as usize) & 0xffff)
    }
}

impl From<&str> for Expression {
    fn from(s: &str) -> Self {
        let trimmed = s.trim();
        if is_valid_ident_str(trimmed) {
            return Self::identifier(trimmed);
        }
        match parse_expr(trimmed) {
            Ok((rest, expr)) if rest.trim().is_empty() => expr,
            Ok((rest, _)) => panic!(
                "Invalid expression {:?}: unexpected trailing characters {:?}",
                s, rest
            ),
            Err(e) => panic!("Invalid expression {:?}: {}", s, e),
        }
    }
}

impl From<String> for Expression {
    fn from(s: String) -> Self {
        Self::from(s.as_str())
    }
}

impl From<&String> for Expression {
    fn from(s: &String) -> Self {
        Self::from(s.as_str())
    }
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum CompareOp {
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
}

impl CompareOp {
    pub fn eval(&self, lhs: Address, rhs: Address) -> bool {
        match self {
            CompareOp::Eq => lhs == rhs,
            CompareOp::Ne => lhs != rhs,
            CompareOp::Lt => lhs < rhs,
            CompareOp::Le => lhs <= rhs,
            CompareOp::Gt => lhs > rhs,
            CompareOp::Ge => lhs >= rhs,
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            CompareOp::Eq => "==",
            CompareOp::Ne => "!=",
            CompareOp::Lt => "<",
            CompareOp::Le => "<=",
            CompareOp::Gt => ">",
            CompareOp::Ge => ">=",
        }
    }
}

#[derive(Debug, PartialEq, Clone)]
pub enum Operand {
    Implicit,
    Immediate { e: Expression },
    Absolute { e: Expression }, // this might actually be zero page, or relative, but parser doesn't know about that
    AbsoluteCommaX { e: Expression }, // also might be zp
    AbsoluteCommaY { e: Expression }, //   "    "   "  "
    IndirectIndexed { e: Expression },
    IndexedIndirect { e: Expression },
    Indirect { e: Expression },
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum WidthHint {
    Auto,
    ZeroPage, // .z
    Word,     // .w
}

#[derive(Debug, PartialEq, Clone)]
pub struct Instruction {
    pub operation: Operation,
    pub operand: Operand,
    pub width: WidthHint,
}

impl Instruction {
    pub fn new(c: Operation, e: Operand) -> Instruction {
        Instruction {
            operation: c,
            operand: e,
            width: WidthHint::Auto,
        }
    }

    pub fn with_width(c: Operation, e: Operand, width: WidthHint) -> Instruction {
        Instruction {
            operation: c,
            operand: e,
            width,
        }
    }
}

#[derive(Debug, PartialEq, Clone)]
pub enum AsmKind {
    Comment,
    Instruction {
        i: Instruction,
    },
    Assignment {
        l: String,
        e: Expression,
    },
    DataTable {
        l: String,
    },
    Dsw {
        v: Vec<Expression>,
    },
    Label {
        v: String,
    },
    Byte {
        values: Vec<Expression>,
    },
    Res {
        count: Expression,
        fill: Option<Expression>,
    },
    Org {
        addr: Expression,
    },
    Align {
        boundary: Expression,
        fill: Option<Expression>,
    },
    Assert {
        lhs: Expression,
        op: CompareOp,
        rhs: Expression,
        msg: Option<String>,
    },
    BeginScope,
    EndScope,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SourceLoc {
    pub origin: Arc<str>,
    pub line: u32,
    pub snippet: Arc<str>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct AsmNode {
    pub kind: AsmKind,
    pub loc: Option<SourceLoc>,
}

impl AsmNode {
    pub fn new(kind: AsmKind) -> Self {
        Self { kind, loc: None }
    }

    pub fn with_loc(mut self, loc: SourceLoc) -> Self {
        self.loc = Some(loc);
        self
    }
}

fn parse_decimal(input: &str) -> IResult<&str, Address> {
    map_res(delimited(space0, digit1, space0), Address::from_str)(input)
}

fn parse_hex(input: &str) -> IResult<&str, Address> {
    fn tohex(x: &str) -> Result<Address, ParseIntError> {
        let clean: String = x.chars().filter(|c| *c != '_').collect();
        Address::from_str_radix(&clean, 16)
    }
    preceded(
        space0,
        preceded(
            tag("$"),
            map_res(
                recognize(pair(hex_digit1, many0(alt((hex_digit1, tag("_")))))),
                tohex,
            ),
        ),
    )(input)
}

fn parse_binary(input: &str) -> IResult<&str, Address> {
    fn tobin(x: &str) -> Result<Address, ParseIntError> {
        let clean: String = x.chars().filter(|c| *c != '_').collect();
        Address::from_str_radix(&clean, 2)
    }
    preceded(
        space0,
        preceded(
            tag("%"),
            map_res(recognize(pair(one_of("01"), many0(one_of("01_")))), tobin),
        ),
    )(input)
}

fn parse_integer(input: &str) -> IResult<&str, Address> {
    alt((parse_hex, parse_binary, parse_decimal))(input)
}

fn parse_identifier(input: &str) -> IResult<&str, &str> {
    delimited(
        space0,
        alt((
            tag("*"),
            recognize(tuple((
                many0(char('@')),
                alt((alpha1, tag("_"))),
                many0(alt((alphanumeric1, tag("_")))),
            ))),
        )),
        space0,
    )(input)
}

fn parse_label(input: &str) -> IResult<&str, &str> {
    terminated(parse_identifier, tag(":"))(input)
}

fn parse_include_table(input: &str) -> IResult<&str, &str> {
    preceded(space0, preceded(tag(".include_table"), parse_identifier))(input)
}

fn parse_dsw(input: &str) -> IResult<&str, Vec<Expression>> {
    preceded(
        space0,
        preceded(tag(".dsw"), separated_list1(tag(","), parse_expr)),
    )(input)
}
fn parse_assignment(input: &str) -> IResult<&str, (&str, Expression)> {
    separated_pair(
        parse_identifier,
        delimited(space0, tag("="), space0),
        parse_expr,
    )(input)
}

fn parse_integer_expr(input: &str) -> IResult<&str, Expression> {
    parse_integer(input).map(|(next_input, res)| (next_input, Expression::Literal { v: res }))
}

fn parse_identifier_expr(input: &str) -> IResult<&str, Expression> {
    parse_identifier(input)
        .map(|(next_input, res)| (next_input, Expression::Identifier { n: res.to_string() }))
}

fn parse_paren_expr(input: &str) -> IResult<&str, Expression> {
    delimited(
        delimited(space0, char('('), space0),
        parse_expr,
        delimited(space0, char(')'), space0),
    )(input)
}

fn parse_primary_expr(input: &str) -> IResult<&str, Expression> {
    alt((parse_integer_expr, parse_identifier_expr, parse_paren_expr))(input)
}

fn parse_lo_expr(input: &str) -> IResult<&str, Expression> {
    preceded(delimited(space0, char('<'), space0), parse_unary_expr)(input)
        .map(|(next_input, res)| (next_input, Expression::LoByte { e: Box::new(res) }))
}

fn parse_hi_expr(input: &str) -> IResult<&str, Expression> {
    preceded(delimited(space0, char('>'), space0), parse_unary_expr)(input)
        .map(|(next_input, res)| (next_input, Expression::HiByte { e: Box::new(res) }))
}

fn parse_neg_expr(input: &str) -> IResult<&str, Expression> {
    preceded(delimited(space0, char('-'), space0), parse_unary_expr)(input)
        .map(|(next_input, res)| (next_input, Expression::Neg { e: Box::new(res) }))
}

fn parse_not_expr(input: &str) -> IResult<&str, Expression> {
    preceded(delimited(space0, char('~'), space0), parse_unary_expr)(input)
        .map(|(next_input, res)| (next_input, Expression::BitNot { e: Box::new(res) }))
}

fn parse_unary_expr(input: &str) -> IResult<&str, Expression> {
    alt((
        parse_lo_expr,
        parse_hi_expr,
        parse_neg_expr,
        parse_not_expr,
        parse_primary_expr,
    ))(input)
}

fn parse_multiplicative_expr(input: &str) -> IResult<&str, Expression> {
    let (input, mut expr) = parse_unary_expr(input)?;
    let (input, reminders) = many0(tuple((
        delimited(space0, one_of("*/%"), space0),
        parse_unary_expr,
    )))(input)?;
    for (op, next_expr) in reminders {
        expr = match op {
            '*' => Expression::product(expr, next_expr),
            '/' => Expression::quotient(expr, next_expr),
            '%' => Expression::remainder(expr, next_expr),
            _ => unreachable!(),
        };
    }
    Ok((input, expr))
}

fn parse_additive_expr(input: &str) -> IResult<&str, Expression> {
    let (input, mut expr) = parse_multiplicative_expr(input)?;
    let (input, reminders) = many0(tuple((
        delimited(space0, one_of("+-"), space0),
        parse_multiplicative_expr,
    )))(input)?;
    for (op, next_expr) in reminders {
        expr = match op {
            '+' => Expression::sum(expr, next_expr),
            '-' => Expression::diff(expr, next_expr),
            _ => unreachable!(),
        };
    }
    Ok((input, expr))
}

fn parse_shift_expr(input: &str) -> IResult<&str, Expression> {
    let (input, mut expr) = parse_additive_expr(input)?;
    let (input, reminders) = many0(tuple((
        delimited(space0, alt((tag("<<"), tag(">>"))), space0),
        parse_additive_expr,
    )))(input)?;
    for (op, next_expr) in reminders {
        expr = match op {
            "<<" => Expression::shift_left(expr, next_expr),
            ">>" => Expression::shift_right(expr, next_expr),
            _ => unreachable!(),
        };
    }
    Ok((input, expr))
}

fn parse_bitand_expr(input: &str) -> IResult<&str, Expression> {
    let (input, mut expr) = parse_shift_expr(input)?;
    let (input, reminders) = many0(tuple((
        delimited(space0, char('&'), space0),
        parse_shift_expr,
    )))(input)?;
    for (_, next_expr) in reminders {
        expr = Expression::bit_and(expr, next_expr);
    }
    Ok((input, expr))
}

fn parse_bitxor_expr(input: &str) -> IResult<&str, Expression> {
    let (input, mut expr) = parse_bitand_expr(input)?;
    let (input, reminders) = many0(tuple((
        delimited(space0, char('^'), space0),
        parse_bitand_expr,
    )))(input)?;
    for (_, next_expr) in reminders {
        expr = Expression::bit_xor(expr, next_expr);
    }
    Ok((input, expr))
}

fn parse_bitor_expr(input: &str) -> IResult<&str, Expression> {
    let (input, mut expr) = parse_bitxor_expr(input)?;
    let (input, reminders) = many0(tuple((
        delimited(space0, char('|'), space0),
        parse_bitxor_expr,
    )))(input)?;
    for (_, next_expr) in reminders {
        expr = Expression::bit_or(expr, next_expr);
    }
    Ok((input, expr))
}

pub fn parse_expr(input: &str) -> IResult<&str, Expression> {
    parse_bitor_expr(input)
}

fn parse_operation(input: &str) -> IResult<&str, (Operation, WidthHint)> {
    let (input, _) = space0(input)?;
    let mut char_indices = input.char_indices();
    let mut count = 0;
    let mut third_end = 0;
    while let Some((idx, ch)) = char_indices.next() {
        if !ch.is_ascii_alphabetic() {
            return Err(nom::Err::Error(nom::error::Error::new(
                input,
                nom::error::ErrorKind::Tag,
            )));
        }
        count += 1;
        if count == 3 {
            third_end = idx + ch.len_utf8();
            break;
        }
    }
    if count < 3 {
        return Err(nom::Err::Error(nom::error::Error::new(
            input,
            nom::error::ErrorKind::Tag,
        )));
    }
    let mnemonic_str = &input[..third_end];
    let op = Operation::from(mnemonic_str);
    if op == Operation::UNKNOWN {
        return Err(nom::Err::Error(nom::error::Error::new(
            input,
            nom::error::ErrorKind::Tag,
        )));
    }

    let rest = &input[third_end..];
    let (after_op, hint) = if rest.starts_with('.') {
        if rest.len() >= 2 && (rest.starts_with(".z") || rest.starts_with(".Z")) {
            let after = &rest[2..];
            if after.is_empty() || {
                let next_char = after.chars().next().unwrap();
                !next_char.is_ascii_alphanumeric() && next_char != '_' && next_char != '.'
            } {
                (after, WidthHint::ZeroPage)
            } else {
                return Err(nom::Err::Error(nom::error::Error::new(
                    rest,
                    nom::error::ErrorKind::Tag,
                )));
            }
        } else if rest.len() >= 2 && (rest.starts_with(".w") || rest.starts_with(".W")) {
            let after = &rest[2..];
            if after.is_empty() || {
                let next_char = after.chars().next().unwrap();
                !next_char.is_ascii_alphanumeric() && next_char != '_' && next_char != '.'
            } {
                (after, WidthHint::Word)
            } else {
                return Err(nom::Err::Error(nom::error::Error::new(
                    rest,
                    nom::error::ErrorKind::Tag,
                )));
            }
        } else {
            return Err(nom::Err::Error(nom::error::Error::new(
                rest,
                nom::error::ErrorKind::Tag,
            )));
        }
    } else {
        if rest.is_empty() || {
            let next_char = rest.chars().next().unwrap();
            !next_char.is_ascii_alphanumeric() && next_char != '_'
        } {
            (rest, WidthHint::Auto)
        } else {
            return Err(nom::Err::Error(nom::error::Error::new(
                input,
                nom::error::ErrorKind::Tag,
            )));
        }
    };

    let (remaining, _) = space0(after_op)?;
    Ok((remaining, (op, hint)))
}

fn parse_operand(input: &str) -> IResult<&str, Operand> {
    //fn implicit(input:&str) -> IResult<&str, Operand> {          Operand::Implicit}
    fn immediate(input: &str) -> IResult<&str, Operand> {
        preceded(tag("#"), parse_expr)(input).map(|(ni, e)| (ni, Operand::Immediate { e: e }))
    }
    fn absolute(input: &str) -> IResult<&str, Operand> {
        parse_expr(input).map(|(ni, e)| (ni, Operand::Absolute { e: e }))
    }
    fn absolute_comma_x(input: &str) -> IResult<&str, Operand> {
        terminated(parse_expr, tag(",x"))(input)
            .map(|(ni, e)| (ni, Operand::AbsoluteCommaX { e: e }))
    }
    fn absolute_comma_y(input: &str) -> IResult<&str, Operand> {
        terminated(parse_expr, tag(",y"))(input)
            .map(|(ni, e)| (ni, Operand::AbsoluteCommaY { e: e }))
    }
    fn indirect_indexed(input: &str) -> IResult<&str, Operand> {
        delimited(tag("("), parse_expr, tag("),y"))(input)
            .map(|(ni, e)| (ni, Operand::IndirectIndexed { e: e }))
    }
    fn indexed_indirect(input: &str) -> IResult<&str, Operand> {
        delimited(tag("("), parse_expr, tag(",x)"))(input)
            .map(|(ni, e)| (ni, Operand::IndexedIndirect { e: e }))
    }
    fn indirect(input: &str) -> IResult<&str, Operand> {
        delimited(
            tag("("),
            parse_expr,
            tuple((tag(")"), peek(preceded(space0, alt((eof, tag(";"))))))),
        )(input)
        .map(|(ni, e)| (ni, Operand::Indirect { e: e }))
    }
    delimited(
        space0,
        alt((
            immediate,
            indirect_indexed,
            indexed_indirect,
            indirect,
            absolute_comma_x,
            absolute_comma_y,
            absolute,
        )),
        space0,
    )(input)
}

fn parse_instruction(input: &str) -> IResult<&str, Instruction> {
    fn explicit_oper(input: &str) -> IResult<&str, Instruction> {
        tuple((parse_operation, space0, parse_operand))(input).map(
            |(next_input, ((operation, width), _, operand))| {
                (
                    next_input,
                    Instruction {
                        operation,
                        operand,
                        width,
                    },
                )
            },
        )
    }
    fn implicit_oper(input: &str) -> IResult<&str, Instruction> {
        parse_operation(input).map(|(next_input, (operation, width))| {
            (
                next_input,
                Instruction {
                    operation,
                    operand: Operand::Implicit,
                    width,
                },
            )
        })
    }
    alt((explicit_oper, implicit_oper))(input)
}

fn parse_comment(input: &str) -> IResult<&str, ()> {
    tuple((space0, char(';'), not_line_ending))(input).map(|(ni, _)| (ni, ()))
}

fn parse_byt(input: &str) -> IResult<&str, Vec<Expression>> {
    preceded(
        space0,
        preceded(
            tag(".byt"),
            separated_list1(delimited(space0, tag(","), space0), parse_expr),
        ),
    )(input)
}

fn parse_res(input: &str) -> IResult<&str, (Expression, Option<Expression>)> {
    preceded(
        space0,
        preceded(
            tag(".res"),
            pair(
                parse_expr,
                opt(preceded(delimited(space0, tag(","), space0), parse_expr)),
            ),
        ),
    )(input)
}

fn parse_org(input: &str) -> IResult<&str, Expression> {
    preceded(space0, preceded(tag(".org"), parse_expr))(input)
}

fn parse_align(input: &str) -> IResult<&str, (Expression, Option<Expression>)> {
    preceded(
        space0,
        preceded(
            tag(".align"),
            pair(
                parse_expr,
                opt(preceded(delimited(space0, tag(","), space0), parse_expr)),
            ),
        ),
    )(input)
}

fn parse_compare_op(input: &str) -> IResult<&str, CompareOp> {
    delimited(
        space0,
        alt((
            value(CompareOp::Eq, tag("==")),
            value(CompareOp::Ne, tag("!=")),
            value(CompareOp::Le, tag("<=")),
            value(CompareOp::Ge, tag(">=")),
            value(CompareOp::Lt, tag("<")),
            value(CompareOp::Gt, tag(">")),
        )),
        space0,
    )(input)
}

fn parse_string_literal(input: &str) -> IResult<&str, String> {
    delimited(
        char('"'),
        map(take_while(|c| c != '"'), |s: &str| s.to_string()),
        char('"'),
    )(input)
}

fn parse_assert(input: &str) -> IResult<&str, AsmKind> {
    preceded(
        space0,
        preceded(
            tag(".assert"),
            tuple((
                parse_expr,
                parse_compare_op,
                parse_expr,
                opt(preceded(
                    delimited(space0, tag(","), space0),
                    delimited(space0, parse_string_literal, space0),
                )),
            )),
        ),
    )(input)
    .map(|(next_input, (lhs, op, rhs, msg))| (next_input, AsmKind::Assert { lhs, op, rhs, msg }))
}

fn parse_begin_scope(input: &str) -> IResult<&str, AsmKind> {
    preceded(space0, value(AsmKind::BeginScope, tag(".(")))(input)
}

fn parse_end_scope(input: &str) -> IResult<&str, AsmKind> {
    preceded(space0, value(AsmKind::EndScope, tag(".)")))(input)
}

fn parse_non_comment_item(input: &str) -> IResult<&str, AsmKind> {
    alt((
        parse_begin_scope,
        parse_end_scope,
        map(parse_label, |v: &str| AsmKind::Label { v: v.to_string() }),
        map(parse_assignment, |(l, e)| AsmKind::Assignment {
            l: l.to_string(),
            e,
        }),
        map(parse_dsw, |v| AsmKind::Dsw { v }),
        map(parse_byt, |values| AsmKind::Byte { values }),
        map(parse_res, |(count, fill)| AsmKind::Res { count, fill }),
        map(parse_org, |addr| AsmKind::Org { addr }),
        map(parse_align, |(boundary, fill)| AsmKind::Align {
            boundary,
            fill,
        }),
        parse_assert,
        map(parse_include_table, |l| AsmKind::DataTable {
            l: l.to_string(),
        }),
        map(parse_instruction, |i| AsmKind::Instruction { i }),
    ))(input)
}

pub fn parse_line(input: &str) -> IResult<&str, Vec<AsmKind>> {
    terminated(
        alt((
            map(
                tuple((
                    parse_non_comment_item,
                    parse_non_comment_item,
                    opt(parse_comment),
                )),
                |(a, b, _)| vec![a, b],
            ),
            map(
                tuple((parse_non_comment_item, opt(parse_comment))),
                |(a, _)| vec![a],
            ),
            map(opt(parse_comment), |_| vec![]),
        )),
        space0,
    )(input)
}

pub(crate) fn parse_located_lines<'a, I>(
    origin: Arc<str>,
    lines: I,
) -> Result<Vec<AsmNode>, LdastaError>
where
    I: IntoIterator<Item = (u32, &'a str)>,
{
    let mut nodes = Vec::new();
    for (line_num, line) in lines {
        let loc = SourceLoc {
            origin: origin.clone(),
            line: line_num,
            snippet: Arc::from(line),
        };
        match parse_line(line) {
            Ok((remainder, kinds)) => {
                if !remainder.trim().is_empty() {
                    return Err(LdastaError::new(LdastaErrorKind::SyntaxError {
                        message: format!("Unexpected trailing characters: '{}'", remainder.trim()),
                    })
                    .with_loc(loc));
                }
                for kind in kinds {
                    nodes.push(AsmNode {
                        kind,
                        loc: Some(loc.clone()),
                    });
                }
            }
            Err(e) => {
                return Err(LdastaError::new(LdastaErrorKind::SyntaxError {
                    message: format!("Failed to parse line: {}", e),
                })
                .with_loc(loc));
            }
        }
    }
    Ok(nodes)
}

pub fn parse_lines<'a, I>(src: I) -> Result<Vec<AsmNode>, LdastaError>
where
    I: IntoIterator<Item = &'a str>,
{
    parse_located_lines(
        Arc::from("<input>"),
        src.into_iter()
            .enumerate()
            .map(|(idx, line)| ((idx + 1) as u32, line)),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::AsmKind::{DataTable, Dsw};

    #[test]
    fn test_codefrag() {
        let src = [
            (0, ""),
            (1, "decode_dst=unroll"),
            (1, "    lda#36+128"),
            (1, "initmem:"),
            (
                1,
                "    sta $7d00,y   ; we don't really care where in 7dxx we start, but 7d34 will do just fine.",
            ), //TODO waaaat
            (2, "c:  iny"),
        ];
        for (k, line) in src {
            let items = parse_line(line);
            println!(
                "=============================================================================="
            );
            println!();
            println!("{}", line);
            println!("{:?}", items);
            println!();
            assert_eq!(k, items.unwrap().1.len());
        }
    }
    #[test]
    fn test_item() {
        let i = Expression::literal;
        let tests = [
            (
                "dave=23",
                Ok((
                    "",
                    AsmKind::Assignment {
                        l: "dave".to_string(),
                        e: i(23),
                    },
                )),
            ),
            (
                " lda#23",
                Ok((
                    "",
                    AsmKind::Instruction {
                        i: Instruction::new(Operation::LDA, Operand::Immediate { e: i(23) }),
                    },
                )),
            ),
            (
                "moin:",
                Ok((
                    "",
                    AsmKind::Label {
                        v: "moin".to_string(),
                    },
                )),
            ),
        ];
        for (input, expected_res) in tests {
            let res = parse_non_comment_item(input);
            assert_eq!(res, expected_res);
        }
    }
    #[test]
    fn test_comment() {
        let tests = [("; words\n", Ok(("\n", ()))), (";'044c.", Ok(("", ())))];
        for (input, expected_res) in tests {
            let res = parse_comment(input);
            assert_eq!(res, expected_res);
        }
    }

    #[test]
    fn test_dsw() {
        let l = Expression::literal;
        let i = Expression::identifier;
        let s = Expression::sum;

        let tests = [
            (".dsw $080d", Ok(("", Dsw { v: vec![l(0x080d)] }))),
            (
                ".dsw 1+2,wop, $080d",
                Ok((
                    "",
                    Dsw {
                        v: vec![s(l(1), l(2)), i("wop"), l(2061)],
                    },
                )),
            ),
        ];
        for (input, expected_res) in tests {
            let res = parse_non_comment_item(input);
            assert_eq!(res, expected_res);
        }
    }

    #[test]
    fn test_include_table() {
        let tests = [(
            ".include_table   frog",
            Ok(("", DataTable { l: "frog".into() })),
        )];
        for (input, expected_res) in tests {
            let res = parse_non_comment_item(input);
            assert_eq!(res, expected_res);
        }
    }
    #[test]
    fn test_label() {
        let tests = [("decode:", Ok(("", "decode"))), ("l1: ", Ok((" ", "l1")))];
        for (input, expected_res) in tests {
            let res = parse_label(input);
            assert_eq!(res, expected_res);
        }
    }
    #[test]
    fn test_integer() {
        let tests = [
            ("$d020", Ok(("", 53280))),
            ("$D418", Ok(("", 54296))),
            ("$12_34", Ok(("", 0x1234))),
            ("%10100101", Ok(("", 165))),
            ("%0", Ok(("", 0))),
            ("%1", Ok(("", 1))),
            ("%1100_1010", Ok(("", 0xca))),
            ("044c.", Ok(("c.", 44))),
        ];
        for (input, expected_res) in tests {
            let res = parse_integer(input);
            assert_eq!(res, expected_res);
        }
    }
    #[test]
    fn test_ident() {
        let res = parse_identifier(" _3smol fruit");
        assert_eq!(res, Ok(("fruit", "_3smol")));

        let res = parse_operation("lda:");
        assert_eq!(res, Ok((":", (Operation::LDA, WidthHint::Auto))));
        let res = parse_operation(" rol ");
        assert_eq!(res, Ok(("", (Operation::ROL, WidthHint::Auto))));
        let res = parse_operation("lda.z $10");
        assert_eq!(res, Ok(("$10", (Operation::LDA, WidthHint::ZeroPage))));
        let res = parse_operation("sta.w $0000");
        assert_eq!(res, Ok(("$0000", (Operation::STA, WidthHint::Word))));
        let res = parse_operation("LDA.W $00");
        assert_eq!(res, Ok(("$00", (Operation::LDA, WidthHint::Word))));
        let res = parse_operation("ldx.z zp,y");
        assert_eq!(res, Ok(("zp,y", (Operation::LDX, WidthHint::ZeroPage))));
        assert!(parse_operation("ldax $10").is_err());
        assert!(parse_operation("lda.zp $10").is_err());
        assert!(parse_operation("lda.foo $10").is_err());
    }
    #[test]
    fn test_term() {
        let tests = [
            ("$d020", Ok(("", Expression::Literal { v: 53280 }))),
            ("$D418", Ok(("", Expression::Literal { v: 54296 }))),
            (
                "dave.",
                Ok((
                    ".",
                    Expression::Identifier {
                        n: "dave".to_string(),
                    },
                )),
            ),
            (
                "<$d020",
                Ok((
                    "",
                    Expression::LoByte {
                        e: Box::new(Expression::Literal { v: 53280 }),
                    },
                )),
            ),
            (
                ">$D418",
                Ok((
                    "",
                    Expression::HiByte {
                        e: Box::new(Expression::Literal { v: 54296 }),
                    },
                )),
            ),
            (
                "<dave.",
                Ok((
                    ".",
                    Expression::LoByte {
                        e: Box::new(Expression::Identifier {
                            n: "dave".to_string(),
                        }),
                    },
                )),
            ),
            (
                ">dave.",
                Ok((
                    ".",
                    Expression::HiByte {
                        e: Box::new(Expression::Identifier {
                            n: "dave".to_string(),
                        }),
                    },
                )),
            ),
        ];
        for (input, expected_res) in tests {
            let res = parse_unary_expr(input);
            assert_eq!(res, expected_res);
        }
    }
    #[test]
    fn test_expr() {
        let res = parse_expr("$d020");
        assert_eq!(res, Ok(("", Expression::literal(0xd020))));
        let i = Expression::identifier;
        let s = Expression::sum;
        let d = Expression::diff;
        let l = Expression::literal;
        let lo = Expression::lo_byte;
        let hi = Expression::hi_byte;

        let tests = [
            ("*+b+c", Ok(("", s(s(i("*"), i("b")), i("c"))))),
            ("a-b+c", Ok(("", s(d(i("a"), i("b")), i("c"))))),
            ("a-b-c", Ok(("", d(d(i("a"), i("b")), i("c"))))),
            ("<$1234+5", Ok(("", s(lo(l(0x1234)), l(5))))),
            (">$d020-1", Ok(("", d(hi(l(0xd020)), l(1))))),
            ("<($1234+5)", Ok(("", lo(s(l(0x1234), l(5)))))),
        ];
        for (input, expected_res) in tests {
            let res = parse_expr(input);
            assert_eq!(res, expected_res);
        }
    }
    #[test]
    fn test_assignment() {
        let tests = [
            (
                "unroll=$3fd9",
                Ok(("", ("unroll", Expression::literal(0x3fd9)))),
            ),
            ("oTYA  = $98", Ok(("", ("oTYA", Expression::literal(0x98))))),
            (
                "decode_dst=unroll",
                Ok(("", ("decode_dst", Expression::identifier("unroll")))),
            ),
        ];
        for (input, expected_res) in tests {
            let res = parse_assignment(input);
            assert_eq!(res, expected_res);
        }
    }

    #[test]
    fn test_operands() {
        let i = Expression::literal;
        let lo = Expression::lo_byte;
        let hi = Expression::hi_byte;
        let tests = [
            (" #23   ", Ok(("", Operand::Immediate { e: i(23) }))),
            (" #<23   ", Ok(("", Operand::Immediate { e: lo(i(23)) }))),
            (" #>23   ", Ok(("", Operand::Immediate { e: hi(i(23)) }))),
            (
                " #<$1234 ",
                Ok(("", Operand::Immediate { e: lo(i(0x1234)) })),
            ),
            (
                " #>$1234 ",
                Ok(("", Operand::Immediate { e: hi(i(0x1234)) })),
            ),
            ("  23   ", Ok(("", Operand::Absolute { e: i(23) }))),
            ("  23,x ", Ok(("", Operand::AbsoluteCommaX { e: i(23) }))),
            ("  23,y ", Ok(("", Operand::AbsoluteCommaY { e: i(23) }))),
            (" (23),y", Ok(("", Operand::IndirectIndexed { e: i(23) }))),
            (" (23,x)", Ok(("", Operand::IndexedIndirect { e: i(23) }))),
            (" ($23) ", Ok(("", Operand::Indirect { e: i(0x23) }))),
            (" ($ac00) ", Ok(("", Operand::Indirect { e: i(0xac00) }))),
        ];
        for (input, expected_res) in tests {
            let res = parse_operand(input);
            assert_eq!(res, expected_res);
        }
    }
    #[test]
    fn test_instructions() {
        fn ai(s: &str) -> Operand {
            Operand::Absolute {
                e: Expression::identifier(s),
            }
        }
        fn mi(s: &str) -> Operand {
            Operand::Immediate {
                e: Expression::identifier(s),
            }
        }
        let tests = [
            (
                " rol                 ",
                Ok(("", Instruction::new(Operation::ROL, Operand::Implicit))),
            ),
            (
                " tay                 ",
                Ok(("", Instruction::new(Operation::TAY, Operand::Implicit))),
            ),
            (
                " bcc decblp          ",
                Ok(("", Instruction::new(Operation::BCC, ai("decblp")))),
            ),
            (
                " jsr send_a          ",
                Ok(("", Instruction::new(Operation::JSR, ai("send_a")))),
            ),
            (
                " ldy#oRTS            ",
                Ok(("", Instruction::new(Operation::LDY, mi("oRTS")))),
            ),
            (
                " sty rts_or_tya      ",
                Ok(("", Instruction::new(Operation::STY, ai("rts_or_tya")))),
            ),
            (
                " bcs carryver        ",
                Ok(("", Instruction::new(Operation::BCS, ai("carryver")))),
            ),
            (
                " lda dp+1+1          ",
                Ok((
                    "",
                    Instruction::new(
                        Operation::LDA,
                        Operand::Absolute {
                            e: Expression::sum(
                                Expression::sum(
                                    Expression::identifier("dp"),
                                    Expression::literal(1),
                                ),
                                Expression::literal(1),
                            ),
                        },
                    ),
                )),
            ),
            (
                " lda  swd-128,x      ",
                Ok((
                    "",
                    Instruction::new(
                        Operation::LDA,
                        Operand::AbsoluteCommaX {
                            e: Expression::diff(
                                Expression::identifier("swd"),
                                Expression::literal(128),
                            ),
                        },
                    ),
                )),
            ),
            (
                " sta bk0,y           ",
                Ok((
                    "",
                    Instruction::new(
                        Operation::STA,
                        Operand::AbsoluteCommaY {
                            e: Expression::identifier("bk0"),
                        },
                    ),
                )),
            ),
            (
                " lax (bytekeys+0),y  ",
                Ok((
                    "",
                    Instruction::new(
                        Operation::LAX,
                        Operand::IndirectIndexed {
                            e: Expression::sum(
                                Expression::identifier("bytekeys"),
                                Expression::literal(0),
                            ),
                        },
                    ),
                )),
            ),
            (
                " sta (sp+2,x)  ",
                Ok((
                    "",
                    Instruction::new(
                        Operation::STA,
                        Operand::IndexedIndirect {
                            e: Expression::sum(
                                Expression::identifier("sp"),
                                Expression::literal(2),
                            ),
                        },
                    ),
                )),
            ),
            (
                " lda swd-128,x       ",
                Ok((
                    "",
                    Instruction::new(
                        Operation::LDA,
                        Operand::AbsoluteCommaX {
                            e: Expression::diff(
                                Expression::identifier("swd"),
                                Expression::literal(128),
                            ),
                        },
                    ),
                )),
            ),
            (
                " sta (bytekeys+0),y  ",
                Ok((
                    "",
                    Instruction::new(
                        Operation::STA,
                        Operand::IndirectIndexed {
                            e: Expression::sum(
                                Expression::identifier("bytekeys"),
                                Expression::literal(0),
                            ),
                        },
                    ),
                )),
            ),
            (
                " lda#<$1234          ",
                Ok((
                    "",
                    Instruction::new(
                        Operation::LDA,
                        Operand::Immediate {
                            e: Expression::lo_byte(Expression::literal(0x1234)),
                        },
                    ),
                )),
            ),
            (
                " lda#>$1234          ",
                Ok((
                    "",
                    Instruction::new(
                        Operation::LDA,
                        Operand::Immediate {
                            e: Expression::hi_byte(Expression::literal(0x1234)),
                        },
                    ),
                )),
            ),
            (
                " jmp ($ac00)         ",
                Ok((
                    "",
                    Instruction::new(
                        Operation::JMP,
                        Operand::Indirect {
                            e: Expression::literal(0xac00),
                        },
                    ),
                )),
            ),
            (
                " lda.z $10           ",
                Ok((
                    "",
                    Instruction::with_width(
                        Operation::LDA,
                        Operand::Absolute {
                            e: Expression::literal(0x10),
                        },
                        WidthHint::ZeroPage,
                    ),
                )),
            ),
            (
                " sta.w $0000         ",
                Ok((
                    "",
                    Instruction::with_width(
                        Operation::STA,
                        Operand::Absolute {
                            e: Expression::literal(0),
                        },
                        WidthHint::Word,
                    ),
                )),
            ),
            (
                " lda.w $00,x         ",
                Ok((
                    "",
                    Instruction::with_width(
                        Operation::LDA,
                        Operand::AbsoluteCommaX {
                            e: Expression::literal(0),
                        },
                        WidthHint::Word,
                    ),
                )),
            ),
            (
                " ldx.z zp,y          ",
                Ok((
                    "",
                    Instruction::with_width(
                        Operation::LDX,
                        Operand::AbsoluteCommaY {
                            e: Expression::identifier("zp"),
                        },
                        WidthHint::ZeroPage,
                    ),
                )),
            ),
            (
                " LDA.W $00           ",
                Ok((
                    "",
                    Instruction::with_width(
                        Operation::LDA,
                        Operand::Absolute {
                            e: Expression::literal(0),
                        },
                        WidthHint::Word,
                    ),
                )),
            ),
        ];
        for (input, expected_res) in tests {
            let res = parse_instruction(input);
            assert_eq!(res, expected_res);
        }
    }

    #[test]
    fn test_lo_hi_evaluation() {
        let mut st = SymbolTable::new();
        st.set_label("symbol", 0x1234);

        let lo_lit = Expression::lo_byte(Expression::literal(0x1234));
        assert_eq!(lo_lit.evaluate_with(&st), Ok(0x34));

        let hi_lit = Expression::hi_byte(Expression::literal(0x1234));
        assert_eq!(hi_lit.evaluate_with(&st), Ok(0x12));

        let lo_sym = Expression::lo_byte(Expression::identifier("symbol"));
        assert_eq!(lo_sym.evaluate_with(&st), Ok(0x34));

        let hi_sym = Expression::hi_byte(Expression::identifier("symbol"));
        assert_eq!(hi_sym.evaluate_with(&st), Ok(0x12));
    }

    #[test]
    fn test_lo_hi_assembly() {
        use crate::Assembler;

        let ai_lo = parse_lines(["lda#<$1234"]).unwrap();
        let res_lo = Assembler::new().assemble(0x0800, &ai_lo).unwrap();

        let ai_34 = parse_lines(["lda#$34"]).unwrap();
        let res_34 = Assembler::new().assemble(0x0800, &ai_34).unwrap();

        assert_eq!(res_lo.data, res_34.data);
        assert_eq!(res_lo.data, vec![0xa9, 0x34]);

        let ai_hi = parse_lines(["lda#>$1234"]).unwrap();
        let res_hi = Assembler::new().assemble(0x0800, &ai_hi).unwrap();

        let ai_12 = parse_lines(["lda#$12"]).unwrap();
        let res_12 = Assembler::new().assemble(0x0800, &ai_12).unwrap();

        assert_eq!(res_hi.data, res_12.data);
        assert_eq!(res_hi.data, vec![0xa9, 0x12]);
    }

    #[test]
    fn test_operator_precedence_and_evaluation() {
        let st = SymbolTable::new();

        // 2 + 3 * 4 == 14
        let (_, e1) = parse_expr("2 + 3 * 4").unwrap();
        assert_eq!(e1.evaluate_with(&st), Ok(14));

        // (2 + 3) * 4 == 20
        let (_, e2) = parse_expr("(2 + 3) * 4").unwrap();
        assert_eq!(e2.evaluate_with(&st), Ok(20));

        // 24 / 4 / 2 == 3 (left-associative)
        let (_, e3) = parse_expr("24 / 4 / 2").unwrap();
        assert_eq!(e3.evaluate_with(&st), Ok(3));

        // 100 % 30 % 7 == 3 (left-associative)
        let (_, e4) = parse_expr("100 % 30 % 7").unwrap();
        assert_eq!(e4.evaluate_with(&st), Ok(3));

        // 1 + 2 << 3 == 24 (additive > shift)
        let (_, e5) = parse_expr("1 + 2 << 3").unwrap();
        assert_eq!(e5.evaluate_with(&st), Ok(24));

        // 16 >> 1 + 1 == 4 (additive > shift)
        let (_, e6) = parse_expr("16 >> 1 + 1").unwrap();
        assert_eq!(e6.evaluate_with(&st), Ok(4));

        // bitwise: | < ^ < &
        // 1 | 2 ^ 3 & 4
        // 3 & 4 = 0, 2 ^ 0 = 2, 1 | 2 = 3
        let (_, e7) = parse_expr("1 | 2 ^ 3 & 4").unwrap();
        assert_eq!(e7.evaluate_with(&st), Ok(3));

        // Unary operators
        let (_, e8) = parse_expr("~%1010").unwrap();
        assert_eq!(e8.evaluate_with(&st), Ok(0xfff5));

        let (_, e9) = parse_expr("-5").unwrap();
        assert_eq!(e9.evaluate_with(&st), Ok(0xfffb));

        // Unary < and > with shifts
        let (_, e10) = parse_expr("<($1234 >> 4)").unwrap();
        assert_eq!(e10.evaluate_with(&st), Ok(0x23));

        let (_, e11) = parse_expr(">($1234 << 4)").unwrap();
        assert_eq!(e11.evaluate_with(&st), Ok(0x23));

        let (_, e12) = parse_expr("<$1234 >> 4").unwrap();
        assert_eq!(e12.evaluate_with(&st), Ok(0x03));
    }

    #[test]
    fn test_disambiguation() {
        let mut st = SymbolTable::new();
        st.set_label("*", 0x1000);

        // * as current PC vs multiplication
        let (_, e1) = parse_expr("* * 2").unwrap();
        assert_eq!(e1.evaluate_with(&st), Ok(0x2000));

        let (_, e2) = parse_expr("2 * *").unwrap();
        assert_eq!(e2.evaluate_with(&st), Ok(0x2000));

        let (_, e3) = parse_expr("* + 4").unwrap();
        assert_eq!(e3.evaluate_with(&st), Ok(0x1004));

        // % as binary literal vs modulo
        let (_, e4) = parse_expr("%1010 % 3").unwrap();
        assert_eq!(e4.evaluate_with(&st), Ok(1));

        let (_, e5) = parse_expr("%1100 & %1010").unwrap();
        assert_eq!(e5.evaluate_with(&st), Ok(8));

        let (_, e6) = parse_expr("10 % %11").unwrap();
        assert_eq!(e6.evaluate_with(&st), Ok(1));
    }

    #[test]
    fn test_division_by_zero_evaluation() {
        let st = SymbolTable::new();

        let (_, e1) = parse_expr("10 / 0").unwrap();
        assert_eq!(e1.evaluate_with(&st), Err(LdastaError::new(LdastaErrorKind::DivisionByZero)));

        let (_, e2) = parse_expr("10 % 0").unwrap();
        assert_eq!(e2.evaluate_with(&st), Err(LdastaError::new(LdastaErrorKind::DivisionByZero)));

        let (_, e3) = parse_expr("10 / (5 - 5)").unwrap();
        assert_eq!(e3.evaluate_with(&st), Err(LdastaError::new(LdastaErrorKind::DivisionByZero)));
    }

    #[test]
    fn test_undefined_symbol_evaluation() {
        let st = SymbolTable::new();

        let (_, e1) = parse_expr("missing").unwrap();
        assert_eq!(
            e1.evaluate_with(&st),
            Err(LdastaError::new(LdastaErrorKind::LabelNotFound("missing".to_string())))
        );

        let (_, e2) = parse_expr("100 / missing").unwrap();
        assert_eq!(
            e2.evaluate_with(&st),
            Err(LdastaError::new(LdastaErrorKind::LabelNotFound("missing".to_string())))
        );

        let (_, e3) = parse_expr("100 % missing").unwrap();
        assert_eq!(
            e3.evaluate_with(&st),
            Err(LdastaError::new(LdastaErrorKind::LabelNotFound("missing".to_string())))
        );

        let (_, e4) = parse_expr("<missing + 1").unwrap();
        assert_eq!(
            e4.evaluate_with(&st),
            Err(LdastaError::new(LdastaErrorKind::LabelNotFound("missing".to_string())))
        );

        let (_, e5) = parse_expr(">missing").unwrap();
        assert_eq!(
            e5.evaluate_with(&st),
            Err(LdastaError::new(LdastaErrorKind::LabelNotFound("missing".to_string())))
        );
    }

    #[test]
    fn test_indirect_jmp_assembly() {
        use crate::Assembler;

        let ai = parse_lines(["jmp ($ac00)"]).unwrap();
        let res = Assembler::new().assemble(0x0800, &ai).unwrap();
        assert_eq!(res.data, vec![0x6c, 0x00, 0xac]);

        let ai_zp = parse_lines(["jmp ($20)"]).unwrap();
        let res_zp = Assembler::new().assemble(0x0800, &ai_zp).unwrap();
        assert_eq!(res_zp.data, vec![0x6c, 0x20, 0x00]);
    }

    #[test]
    fn test_invalid_indirect_assembly() {
        use crate::Assembler;

        let ai_lda = parse_lines(["lda ($ac00)"]).unwrap();
        let res_lda = Assembler::new().assemble(0x0800, &ai_lda).unwrap_err();
        assert_eq!(res_lda.kind, LdastaErrorKind::InvalidAddressingMode);

        let ai_sta = parse_lines(["sta ($ac00)"]).unwrap();
        let res_sta = Assembler::new().assemble(0x0800, &ai_sta).unwrap_err();
        assert_eq!(res_sta.kind, LdastaErrorKind::InvalidAddressingMode);

        let ai_jsr = parse_lines(["jsr ($ac00)"]).unwrap();
        let res_jsr = Assembler::new().assemble(0x0800, &ai_jsr).unwrap_err();
        assert_eq!(res_jsr.kind, LdastaErrorKind::InvalidAddressingMode);

        let ai_bne = parse_lines(["bne ($ac00)"]).unwrap();
        let res_bne = Assembler::new().assemble(0x0800, &ai_bne).unwrap_err();
        assert_eq!(res_bne.kind, LdastaErrorKind::InvalidAddressingMode);
    }

    #[test]
    fn test_pc_relative_assembly() {
        use crate::Assembler;

        let src = ["jmp *+4", "rts", "nop", "target:", "rts"];
        let ai = parse_lines(src).unwrap();
        let res = Assembler::new().assemble(0x0800, &ai).unwrap();
        // jmp at 0x0800 to *+4 (0x0804): 4c 04 08
        // rts (0x0803): 60
        // nop (0x0804): ea
        // target rts (0x0805): 60
        assert_eq!(res.data[0..3], [0x4c, 0x04, 0x08]);
    }

    #[test]
    fn test_directive_parsing() {
        let i = Expression::literal;
        let id = Expression::identifier;

        // .byt
        let (_, item_byt) = parse_non_comment_item(".byt $04, 3, <label, >label").unwrap();
        assert_eq!(
            item_byt,
            AsmKind::Byte {
                values: vec![
                    i(4),
                    i(3),
                    Expression::lo_byte(id("label")),
                    Expression::hi_byte(id("label")),
                ]
            }
        );

        // .res count, fill and .res count
        let (_, item_res1) = parse_non_comment_item(".res 61, $80").unwrap();
        assert_eq!(
            item_res1,
            AsmKind::Res {
                count: i(61),
                fill: Some(i(0x80)),
            }
        );

        let (_, item_res2) = parse_non_comment_item(".res $0900 - *").unwrap();
        assert_eq!(
            item_res2,
            AsmKind::Res {
                count: Expression::diff(i(0x0900), id("*")),
                fill: None,
            }
        );

        // .org
        let (_, item_org) = parse_non_comment_item(".org $c000").unwrap();
        assert_eq!(item_org, AsmKind::Org { addr: i(0xc000) });

        // .align
        let (_, item_align1) = parse_non_comment_item(".align 128").unwrap();
        assert_eq!(
            item_align1,
            AsmKind::Align {
                boundary: i(128),
                fill: None,
            }
        );

        let (_, item_align2) = parse_non_comment_item(".align 256, $ea").unwrap();
        assert_eq!(
            item_align2,
            AsmKind::Align {
                boundary: i(256),
                fill: Some(i(0xea)),
            }
        );

        // .assert with and without message
        let (_, item_assert1) =
            parse_non_comment_item(r#".assert >* == >target, "page crossing""#).unwrap();
        assert_eq!(
            item_assert1,
            AsmKind::Assert {
                lhs: Expression::hi_byte(id("*")),
                op: CompareOp::Eq,
                rhs: Expression::hi_byte(id("target")),
                msg: Some("page crossing".to_string()),
            }
        );

        let (_, item_assert2) = parse_non_comment_item(".assert (* - start) <= 128").unwrap();
        assert_eq!(
            item_assert2,
            AsmKind::Assert {
                lhs: Expression::diff(id("*"), id("start")),
                op: CompareOp::Le,
                rhs: i(128),
                msg: None,
            }
        );

        // Compare ops parsing
        let ops = [
            ("==", CompareOp::Eq),
            ("!=", CompareOp::Ne),
            ("<", CompareOp::Lt),
            ("<=", CompareOp::Le),
            (">", CompareOp::Gt),
            (">=", CompareOp::Ge),
        ];
        for (op_str, expected_op) in ops {
            let input = format!(".assert 1 {} 2", op_str);
            let (_, parsed) = parse_non_comment_item(&input).unwrap();
            assert_eq!(
                parsed,
                AsmKind::Assert {
                    lhs: i(1),
                    op: expected_op,
                    rhs: i(2),
                    msg: None,
                }
            );
        }
    }

    #[test]
    fn test_trailing_whitespace_discarded() {
        let cases = [
            ("   ", 0),
            ("\t", 0),
            (" \t  \t ", 0),
            ("   ; comment   ", 0),
            ("initmem:   ", 1),
            ("  loop:\t ", 1),
            ("initmem:   ; comment   ", 1),
            ("foo = $1234   ", 1),
            ("bar = %1010_0101\t ", 1),
            ("baz = 42   ", 1),
            ("qux = foo   ", 1),
            ("   rts   ", 1),
            ("   lda #$10\t  ", 1),
            ("   lda.z $10   ", 1),
            ("   sta $7d00,y   ", 1),
            ("   .byt $01, $02   ", 1),
            ("   .dsw $080d, $080e   ", 1),
            ("   .res 16, $80   ", 1),
            ("   .org $c000   ", 1),
            ("   .align 256, $ea   ", 1),
            ("   .assert * <= $1000   ", 1),
            ("   .assert * <= $1000, \"ok\"   ", 1),
            ("   .include_table frog   ", 1),
            ("c:  iny   ", 2),
            ("c:  .byt $01, $02\t  ", 2),
            ("a: b:   ", 2),
            ("c:  iny   ; comment\t ", 2),
        ];

        for (line, expected_len) in cases {
            let (remainder, items) = parse_line(line).unwrap();
            assert_eq!(
                remainder, "",
                "expected empty remainder for line {:?}, got {:?}",
                line, remainder
            );
            assert_eq!(
                items.len(),
                expected_len,
                "unexpected item count for line {:?}",
                line
            );
        }

        // Non-whitespace excess characters should still remain unconsumed.
        let excess_cases = [
            ("   junk", "junk", 0),
            ("initmem:   junk", "junk", 1),
            ("foo = $1234   junk", "junk", 1),
            ("lda #$10   junk", "junk", 1),
        ];
        for (line, expected_rem, expected_len) in excess_cases {
            let (remainder, items) = parse_line(line).unwrap();
            assert_eq!(
                remainder, expected_rem,
                "unexpected remainder for line {:?}",
                line
            );
            assert_eq!(
                items.len(),
                expected_len,
                "unexpected item count for line {:?}",
                line
            );
        }
    }

    #[test]
    fn test_scope_and_at_identifier_parsing() {
        // Basic scope open/close items
        assert_eq!(parse_line(".("), Ok(("", vec![AsmKind::BeginScope])));
        assert_eq!(parse_line(".)"), Ok(("", vec![AsmKind::EndScope])));
        assert_eq!(
            parse_line("  .(  ; open scope "),
            Ok(("", vec![AsmKind::BeginScope]))
        );
        assert_eq!(
            parse_line("\t.)\t; close scope"),
            Ok(("", vec![AsmKind::EndScope]))
        );
        assert_eq!(
            parse_line("entry: .("),
            Ok((
                "",
                vec![
                    AsmKind::Label {
                        v: "entry".to_string()
                    },
                    AsmKind::BeginScope
                ]
            ))
        );
        assert_eq!(
            parse_line(".( local:"),
            Ok((
                "",
                vec![
                    AsmKind::BeginScope,
                    AsmKind::Label {
                        v: "local".to_string()
                    }
                ]
            ))
        );
        assert_eq!(
            parse_line("rts .)"),
            Ok((
                "",
                vec![
                    AsmKind::Instruction {
                        i: Instruction::new(Operation::RTS, Operand::Implicit)
                    },
                    AsmKind::EndScope
                ]
            ))
        );

        // Space between '.' and '(' or ')' must NOT parse as scope delimiters
        let (rem_open, items_open) = parse_line(". (").unwrap();
        assert_eq!(items_open, vec![]);
        assert_eq!(rem_open, ". (");

        let (rem_close, items_close) = parse_line(". )").unwrap();
        assert_eq!(items_close, vec![]);
        assert_eq!(rem_close, ". )");

        // @-prefixed identifiers
        assert_eq!(parse_identifier("@wop"), Ok(("", "@wop")));
        assert_eq!(parse_identifier("@@foo"), Ok(("", "@@foo")));
        assert_eq!(parse_identifier("@@@_bar_1"), Ok(("", "@@@_bar_1")));
        assert!(parse_identifier("@").is_err());
        assert!(parse_identifier("@@").is_err());
        assert!(parse_identifier("@123").is_err());
        assert!(parse_identifier("@*").is_err());

        // @-prefixed labels, assignments, and expression references
        assert_eq!(
            parse_line("@outer_label:"),
            Ok((
                "",
                vec![AsmKind::Label {
                    v: "@outer_label".to_string()
                }]
            ))
        );
        assert_eq!(
            parse_line("@@top_label:"),
            Ok((
                "",
                vec![AsmKind::Label {
                    v: "@@top_label".to_string()
                }]
            ))
        );
        assert_eq!(
            parse_line("@wop = 3"),
            Ok((
                "",
                vec![AsmKind::Assignment {
                    l: "@wop".to_string(),
                    e: Expression::literal(3)
                }]
            ))
        );
        assert_eq!(
            parse_line("jsr @@foo"),
            Ok((
                "",
                vec![AsmKind::Instruction {
                    i: Instruction::new(
                        Operation::JSR,
                        Operand::Absolute {
                            e: Expression::identifier("@@foo")
                        }
                    )
                }]
            ))
        );
        assert_eq!(
            parse_line("lda #<@bar"),
            Ok((
                "",
                vec![AsmKind::Instruction {
                    i: Instruction::new(
                        Operation::LDA,
                        Operand::Immediate {
                            e: Expression::lo_byte(Expression::identifier("@bar"))
                        }
                    )
                }]
            ))
        );
        assert_eq!(
            parse_line("lda #<bar"),
            Ok((
                "",
                vec![AsmKind::Instruction {
                    i: Instruction::new(
                        Operation::LDA,
                        Operand::Immediate {
                            e: Expression::lo_byte(Expression::identifier("bar"))
                        }
                    )
                }]
            ))
        );
        assert_eq!(
            parse_line("lda (@ptr),y"),
            Ok((
                "",
                vec![AsmKind::Instruction {
                    i: Instruction::new(
                        Operation::LDA,
                        Operand::IndirectIndexed {
                            e: Expression::identifier("@ptr")
                        }
                    )
                }]
            ))
        );
    }

    #[test]
    fn test_parenthesized_operands_and_expressions() {
        use crate::Assembler;

        let l = Expression::literal;
        let s = Expression::sum;
        let p = Expression::product;

        // Operands starting with '(' that are expressions, not indirect addressing
        assert_eq!(
            parse_operand("(1 + 2) * 3"),
            Ok((
                "",
                Operand::Absolute {
                    e: p(s(l(1), l(2)), l(3))
                }
            ))
        );
        assert_eq!(
            parse_operand("(1 + 2),x"),
            Ok(("", Operand::AbsoluteCommaX { e: s(l(1), l(2)) }))
        );
        assert_eq!(
            parse_operand("(1 + 2) + 3,x"),
            Ok((
                "",
                Operand::AbsoluteCommaX {
                    e: s(s(l(1), l(2)), l(3))
                }
            ))
        );
        assert_eq!(
            parse_operand("(1 + 2) + 3,y"),
            Ok((
                "",
                Operand::AbsoluteCommaY {
                    e: s(s(l(1), l(2)), l(3))
                }
            ))
        );
        assert_eq!(
            parse_operand("(1 + 2) * 3,y"),
            Ok((
                "",
                Operand::AbsoluteCommaY {
                    e: p(s(l(1), l(2)), l(3))
                }
            ))
        );

        // Indirect addressing with parenthesized subexpressions
        assert_eq!(
            parse_operand("((1 + 2) * 3)"),
            Ok((
                "",
                Operand::Indirect {
                    e: p(s(l(1), l(2)), l(3))
                }
            ))
        );
        assert_eq!(
            parse_operand("((1 + 2) * 3),y"),
            Ok((
                "",
                Operand::IndirectIndexed {
                    e: p(s(l(1), l(2)), l(3))
                }
            ))
        );
        assert_eq!(
            parse_operand("((1 + 2) * 3,x)"),
            Ok((
                "",
                Operand::IndexedIndirect {
                    e: p(s(l(1), l(2)), l(3))
                }
            ))
        );
        assert_eq!(
            parse_operand("($ac00) ; indirect jmp"),
            Ok(("; indirect jmp", Operand::Indirect { e: l(0xac00) }))
        );

        // End-to-end assembly with parenthesized expressions in operands and directives
        let src = [
            "base = $1000",
            "lda #(1 + 2) * 3",       // a9 09
            "lda (1 + 2) * 3",        // a5 09 (zp)
            "lda ($10 + 2),x",        // b5 12 (zp,x)
            "lda (base + $20) + 4,y", // b9 24 10 (abs,y)
            "jmp (base + ($10 * 2))", // 6c 20 10 (indirect)
            ".byt -(1 + 2) & $ff",    // fd
            ".dsw (1 + 2) * (3 + 4)", // 15 00
            ".assert (1 + 2) * 3 == 9",
        ];
        let items = parse_lines(src).unwrap();
        let chunk = Assembler::new().assemble(0x0800, &items).unwrap();
        assert_eq!(
            chunk.data,
            vec![
                0xa9, 0x09, // lda #9
                0xa5, 0x09, // lda $09
                0xb5, 0x12, // lda $12,x
                0xb9, 0x24, 0x10, // lda $1024,y
                0x6c, 0x20, 0x10, // jmp ($1020)
                0xfd, // .byt
                0x15, 0x00, // .dsw
            ]
        );
    }
}
