use crate::SymbolTable;
use crate::assembler::{Assembler, preprocess_and_parse};
use crate::utils::DataChunk;
use std::collections::HashMap;
mod emu;
mod lorenz_harness;

#[test]
fn asmtest() {
    let src = concat!("start:\n", "   lda#q\n", "   rts\n");
    let mut st = SymbolTable::new();
    st.set_label("q", 23);

    let ai = preprocess_and_parse(src, &st);

    let assembled = Assembler::new().with_values(&st).assemble(0x080d, &ai);

    assert_eq!(
        assembled,
        Ok(DataChunk {
            data: vec![169u8, 23, 96,],
            addr: 2061,
            symbols: SymbolTable {
                labels: HashMap::from([
                    (String::from("start"), 2061),
                    (String::from("q"), 23),
                    (String::from("*"), 2063)
                ]),
            },
        })
    )
}

#[test]
fn smol() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/examples/simple.asm");
    let src = std::fs::read_to_string(path).unwrap();
    let st = SymbolTable::new();
    let ai = preprocess_and_parse(&src, &st);
    let assembled = Assembler::new()
        .with_values(&st)
        .assemble(0x0800, &ai)
        .unwrap();
    println!("{:?}", assembled);
    println!("{:?}", assembled.symbols);
    assert_eq!(assembled.len(), 3);
    assert_eq!(assembled.data, vec![169, 23, 96]);
    assert_eq!(assembled.symbols.get("start"), Some(&0x0800));
}

#[test]
fn test_lo_hi_byte_assembler() {
    let st = SymbolTable::new();

    // lda#<$1234 should produce the same asm as lda#$34
    let ai_lo = preprocess_and_parse("lda#<$1234", &st);
    let assembled_lo = Assembler::new().assemble(0x0800, &ai_lo).unwrap();

    let ai_expected_lo = preprocess_and_parse("lda#$34", &st);
    let assembled_expected_lo = Assembler::new().assemble(0x0800, &ai_expected_lo).unwrap();

    assert_eq!(assembled_lo.data, assembled_expected_lo.data);
    assert_eq!(assembled_lo.data, vec![0xa9, 0x34]);

    // > should evaluate to the high byte ($12)
    let ai_hi = preprocess_and_parse("lda#>$1234", &st);
    let assembled_hi = Assembler::new().assemble(0x0800, &ai_hi).unwrap();

    let ai_expected_hi = preprocess_and_parse("lda#$12", &st);
    let assembled_expected_hi = Assembler::new().assemble(0x0800, &ai_expected_hi).unwrap();

    assert_eq!(assembled_hi.data, assembled_expected_hi.data);
    assert_eq!(assembled_hi.data, vec![0xa9, 0x12]);
}

#[test]
fn test_lo_hi_byte_with_labels_and_expressions() {
    let src = concat!(
        "start:\n",
        "    lda #<target\n",
        "    ldx #>target\n",
        "    rts\n",
        "target = $5678\n"
    );
    let st = SymbolTable::new();
    let ai = preprocess_and_parse(src, &st);
    let assembled = Assembler::new().assemble(0x0800, &ai).unwrap();
    // lda #$78 (a9 78), ldx #$56 (a2 56), rts (60)
    assert_eq!(assembled.data, vec![0xa9, 0x78, 0xa2, 0x56, 0x60]);

    // Test with asm! macro
    let res = crate::asm!(0x0800, "lda #<target\n ldx #>target\n rts", target = 0xabcd).unwrap();
    assert_eq!(res.data, vec![0xa9, 0xcd, 0xa2, 0xab, 0x60]);
}

#[test]
fn test_enhancements_assembler() {
    let st = SymbolTable::new();

    // Binary literals
    let ai_bin = preprocess_and_parse("lda #%10100101\n ldx #%1100_1010", &st);
    let res_bin = Assembler::new().assemble(0x0800, &ai_bin).unwrap();
    assert_eq!(res_bin.data, vec![0xa9, 0xa5, 0xa2, 0xca]);

    // Operators and precedence
    let ai_ops = preprocess_and_parse("lda #(2 + 3 * 4)\n ldx #(1 + 2 << 3)", &st);
    let res_ops = Assembler::new().assemble(0x0800, &ai_ops).unwrap();
    assert_eq!(res_ops.data, vec![0xa9, 14, 0xa2, 24]);

    // Disambiguation of * and %
    let ai_dis = preprocess_and_parse("lda #(%1010 % 3)\n ldx #(%1100 & %1010)", &st);
    let res_dis = Assembler::new().assemble(0x0800, &ai_dis).unwrap();
    assert_eq!(res_dis.data, vec![0xa9, 1, 0xa2, 8]);

    // Current PC * in instructions
    let ai_pc = preprocess_and_parse("jmp *+4\n rts", &st);
    let res_pc = Assembler::new().assemble(0x0800, &ai_pc).unwrap();
    assert_eq!(res_pc.data, vec![0x4c, 0x04, 0x08, 0x60]);

    // Indirect JMP
    let ai_jmp = preprocess_and_parse("jmp ($ac00)", &st);
    let res_jmp = Assembler::new().assemble(0x0800, &ai_jmp).unwrap();
    assert_eq!(res_jmp.data, vec![0x6c, 0x00, 0xac]);

    // Invalid indirect addressing
    let ai_inv = preprocess_and_parse("lda ($ac00)", &st);
    let res_inv = Assembler::new().assemble(0x0800, &ai_inv);
    assert_eq!(res_inv, Err(crate::LdastaError::InvalidAddressingMode));

    // Division by zero in assembler
    let ai_div = preprocess_and_parse("lda #10 / 0", &st);
    let res_div = Assembler::new().assemble(0x0800, &ai_div);
    assert_eq!(res_div, Err(crate::LdastaError::DivisionByZero));

    // asm! macro tests
    let asm_res = crate::asm!(0x0800, "jmp ($ac00)").unwrap();
    assert_eq!(asm_res.data, vec![0x6c, 0x00, 0xac]);

    let asm_math = crate::asm!(0x0800, "lda #(val >> 4) & %00001111", val = 0x5a).unwrap();
    assert_eq!(asm_math.data, vec![0xa9, 0x05]);
}

fn hexchars(src: &[u8]) -> String {
    src.iter()
        .map(|b| format!("{:02X} ", b))
        .collect::<String>()
}
