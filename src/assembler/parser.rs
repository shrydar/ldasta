#![allow(dead_code)]
use crate::Address;
use crate::SymbolTable;
use crate::opcodes::Operation;
use nom::multi::separated_list1;
use nom::{
    IResult,
    branch::alt,
    bytes::complete::tag,
    character::complete::{
        alpha1, alphanumeric1, char, digit1, hex_digit1, not_line_ending, one_of, space0,
    },
    combinator::{map, map_res, opt, recognize},
    multi::many0,
    sequence::{delimited, pair, preceded, separated_pair, terminated, tuple},
};
use std::num::ParseIntError;
use std::str::FromStr;

#[derive(Debug, PartialEq)]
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
}

impl Expression {
    pub fn evaluate_with(&self, store: &SymbolTable) -> Address {
        match self {
            Self::Literal { v } => *v,
            Self::Identifier { n } => match store.get(n) {
                Some(v) => *v,
                None => 0,
            },
            Self::Sum { lhs, rhs } => lhs.evaluate_with(store) + rhs.evaluate_with(store),
            Self::Diff { lhs, rhs } => lhs.evaluate_with(store) - rhs.evaluate_with(store),
        }
    }
    fn diff(lhs: Expression, rhs: Expression) -> Expression {
        Expression::Diff {
            lhs: Box::new(lhs),
            rhs: Box::new(rhs),
        }
    }
    fn sum(lhs: Expression, rhs: Expression) -> Expression {
        Expression::Sum {
            lhs: Box::new(lhs),
            rhs: Box::new(rhs),
        }
    }
    fn literal(v: Address) -> Expression {
        Expression::Literal { v: v }
    }
    fn identifier(n: &str) -> Expression {
        Expression::Identifier { n: n.into() }
    }
}

#[derive(Debug, PartialEq)]
pub enum Operand {
    Implicit,
    Immediate { e: Expression },
    Absolute { e: Expression }, // this might actually be zero page, or relative, but parser doesn't know about that
    AbsoluteCommaX { e: Expression }, // also might be zp
    AbsoluteCommaY { e: Expression }, //   "    "   "  "
    IndirectIndexed { e: Expression },
    IndexedIndirect { e: Expression },
}

#[derive(Debug, PartialEq)]
pub struct Instruction {
    pub operation: Operation,
    pub operand: Operand,
}

impl Instruction {
    fn new(c: Operation, e: Operand) -> Instruction {
        Instruction {
            operation: c,
            operand: e,
        }
    }
}

#[derive(Debug, PartialEq)]
pub enum Item {
    Comment,
    Instruction { i: Instruction },
    Assignment { l: String, e: Expression },
    DataTable { l: String },
    Dsw { v: Vec<Expression> },
    Label { v: String },
}

fn parse_decimal(input: &str) -> IResult<&str, Address> {
    map_res(delimited(space0, digit1, space0), Address::from_str)(input)
}

fn parse_hex(input: &str) -> IResult<&str, Address> {
    fn tohex(x: &str) -> Result<Address, ParseIntError> {
        Address::from_str_radix(x, 16)
    }
    preceded(space0, preceded(tag("$"), map_res(hex_digit1, tohex)))(input)
}

fn parse_integer(input: &str) -> IResult<&str, Address> {
    alt((parse_hex, parse_decimal))(input)
}

fn parse_identifier(input: &str) -> IResult<&str, &str> {
    delimited(
        space0,
        alt((
            tag("*"),
            recognize(pair(
                alt((alpha1, tag("_"))),
                many0(alt((alphanumeric1, tag("_")))),
            )),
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

fn parse_primary_expr(input: &str) -> IResult<&str, Expression> {
    alt((parse_integer_expr, parse_identifier_expr))(input)
}

fn parse_term_expr(input: &str) -> IResult<&str, Expression> {
    parse_primary_expr(input)
}

fn parse_expr(input: &str) -> IResult<&str, Expression> {
    let (input, mut expr) = parse_term_expr(input)?;

    // Parse zero or more trailing operators and terms
    let (input, reminders) = many0(tuple((
        delimited(space0, one_of("+-"), space0),
        parse_term_expr,
    )))(input)?;

    // Fold left to establish left-associativity
    for (op, next_expr) in reminders {
        expr = match op {
            '+' => Expression::sum(expr, next_expr),
            '-' => Expression::diff(expr, next_expr),
            _ => unreachable!(),
        };
    }

    Ok((input, expr))
}

fn parse_operation(input: &str) -> IResult<&str, Operation> {
    delimited(
        space0,
        recognize(tuple((
            one_of("abcdeijklnoprstx"),
            one_of("abcdehilmnoprstvxy"),
            one_of("acdeiklopqrstvxy"),
        ))), //TODO - only match words of at most three letters
        space0,
    )(input)
    .map(|(next_input, res)| (next_input, res.into()))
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
    delimited(
        space0,
        alt((
            immediate,
            indirect_indexed,
            indexed_indirect,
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
            |(next_input, (operation, _, operand))| {
                (next_input, Instruction { operation, operand })
            },
        )
    }
    fn implicit_oper(input: &str) -> IResult<&str, Instruction> {
        parse_operation(input).map(|(next_input, operation)| {
            (
                next_input,
                Instruction {
                    operation,
                    operand: Operand::Implicit,
                },
            )
        })
    }
    alt((explicit_oper, implicit_oper))(input)
}

fn parse_comment(input: &str) -> IResult<&str, ()> {
    tuple((space0, char(';'), not_line_ending))(input).map(|(ni, _)| (ni, ()))
}

fn parse_non_comment_item(input: &str) -> IResult<&str, Item> {
    alt((
        map(parse_label, |v: &str| Item::Label { v: v.to_string() }),
        map(parse_assignment, |(l, e)| Item::Assignment {
            l: l.to_string(),
            e,
        }),
        map(parse_dsw, |v| Item::Dsw { v }),
        map(parse_include_table, |l| Item::DataTable {
            l: l.to_string(),
        }),
        map(parse_instruction, |i| Item::Instruction { i }),
    ))(input)
}

pub fn parse_line(input: &str) -> IResult<&str, Vec<Item>> {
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
    ))(input)
}

pub fn parse_lines<'a, I>(src: I) -> Vec<Item>
where
    I: IntoIterator<Item = &'a str>,
{
    src.into_iter()
        .map(parse_line)
        .filter_map(|x| x.ok())
        .map(|(remainder, x)| {
            if remainder.len() > 0 {
                println!("excess characters in assembly source: {}", remainder);
            }
            x
        })
        .flatten()
        .collect() // TODO - collect and report errors
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Item::{DataTable, Dsw};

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
                    Item::Assignment {
                        l: "dave".to_string(),
                        e: i(23),
                    },
                )),
            ),
            (
                " lda#23",
                Ok((
                    "",
                    Item::Instruction {
                        i: Instruction::new(Operation::LDA, Operand::Immediate { e: i(23) }),
                    },
                )),
            ),
            (
                "moin:",
                Ok((
                    "",
                    Item::Label {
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
        assert_eq!(res, Ok((":", Operation::LDA)));
        let res = parse_operation(" rol ");
        assert_eq!(res, Ok(("", Operation::ROL)));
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
        ];
        for (input, expected_res) in tests {
            let res = parse_term_expr(input);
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

        let tests = [
            ("*+b+c", Ok(("", s(s(i("*"), i("b")), i("c"))))),
            ("a-b+c", Ok(("", s(d(i("a"), i("b")), i("c"))))),
            ("a-b-c", Ok(("", d(d(i("a"), i("b")), i("c"))))),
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
        let tests = [
            (" #23   ", Ok(("", Operand::Immediate { e: i(23) }))),
            ("  23   ", Ok(("", Operand::Absolute { e: i(23) }))),
            ("  23,x ", Ok(("", Operand::AbsoluteCommaX { e: i(23) }))),
            ("  23,y ", Ok(("", Operand::AbsoluteCommaY { e: i(23) }))),
            (" (23),y", Ok(("", Operand::IndirectIndexed { e: i(23) }))),
            (" (23,x)", Ok(("", Operand::IndexedIndirect { e: i(23) }))),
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
        ];
        for (input, expected_res) in tests {
            let res = parse_instruction(input);
            assert_eq!(res, expected_res);
        }
    }
}
