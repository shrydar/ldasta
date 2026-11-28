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

#[test]
fn test_byte_directive() {
    let st = SymbolTable::new();
    let src = concat!(
        "label = $1234\n",
        ".byt $04, 3, <label, >label\n"
    );
    let ai = preprocess_and_parse(src, &st);
    let assembled = Assembler::new().assemble(0x0800, &ai).unwrap();
    assert_eq!(assembled.data, vec![0x04, 0x03, 0x34, 0x12]);

    // Out-of-range (> 255) error handling
    let src_err = ".byt $04, 300\n";
    let ai_err = preprocess_and_parse(src_err, &st);
    let res_err = Assembler::new().assemble(0x0800, &ai_err);
    assert_eq!(
        res_err,
        Err(crate::LdastaError::ByteOutOfRange {
            pc: 0x0801,
            value: 300
        })
    );

    // asm! macro
    let asm_res = crate::asm!(0x0800, ".byt 1, 2, 3").unwrap();
    assert_eq!(asm_res.data, vec![1, 2, 3]);
}

#[test]
fn test_res_directive() {
    let st = SymbolTable::new();

    // .res with fill byte
    let ai1 = preprocess_and_parse(".res 4, $80", &st);
    let res1 = Assembler::new().assemble(0x0800, &ai1).unwrap();
    assert_eq!(res1.data, vec![0x80, 0x80, 0x80, 0x80]);

    // .res without fill byte (default 0)
    let ai2 = preprocess_and_parse(".res 3", &st);
    let res2 = Assembler::new().assemble(0x0800, &ai2).unwrap();
    assert_eq!(res2.data, vec![0, 0, 0]);

    // .res *-relative count
    let src3 = concat!(
        "lda #1\n",
        "lda #2\n",
        ".res $0810 - *, $ea\n",
        "rts\n"
    );
    let ai3 = preprocess_and_parse(src3, &st);
    let res3 = Assembler::new().assemble(0x0800, &ai3).unwrap();
    // 0x0800: lda #1 (a9 01)
    // 0x0802: lda #2 (a9 02)
    // 0x0804: .res 12, $ea (12 bytes of ea up to 0x0810)
    // 0x0810: rts (60)
    assert_eq!(res3.len(), 17);
    assert_eq!(res3.data[0..4], [0xa9, 0x01, 0xa9, 0x02]);
    assert_eq!(res3.data[4..16], [0xea; 12]);
    assert_eq!(res3.data[16], 0x60);

    // .res fill > 255 error
    let ai_err = preprocess_and_parse(".res 4, 300", &st);
    let res_err = Assembler::new().assemble(0x0800, &ai_err);
    assert_eq!(
        res_err,
        Err(crate::LdastaError::ByteOutOfRange {
            pc: 0x0800,
            value: 300
        })
    );

    // asm! macro
    let asm_res = crate::asm!(0x0800, ".res 2, $ff").unwrap();
    assert_eq!(asm_res.data, vec![0xff, 0xff]);
}

#[test]
fn test_org_directive() {
    let st = SymbolTable::new();

    // .org $c000 at start of program (setting chunk.addr without zero-padding from sa)
    let ai1 = preprocess_and_parse(".org $c000\n lda #$10\n rts", &st);
    let res1 = Assembler::new().assemble(0x0800, &ai1).unwrap();
    assert_eq!(res1.addr, 0xc000);
    assert_eq!(res1.data, vec![0xa9, 0x10, 0x60]);

    // mid-program forward jump (zero-padding the gap)
    let src2 = concat!(
        "lda #1\n",
        ".org $0805\n",
        "rts\n"
    );
    let ai2 = preprocess_and_parse(src2, &st);
    let res2 = Assembler::new().assemble(0x0800, &ai2).unwrap();
    assert_eq!(res2.addr, 0x0800);
    assert_eq!(res2.data, vec![0xa9, 0x01, 0x00, 0x00, 0x00, 0x60]);

    // backwards jump returning OriginBackwards
    let src3 = concat!(
        "lda #1\n",
        "lda #2\n",
        ".org $0801\n"
    );
    let ai3 = preprocess_and_parse(src3, &st);
    let res3 = Assembler::new().assemble(0x0800, &ai3);
    assert_eq!(
        res3,
        Err(crate::LdastaError::OriginBackwards {
            pc: 0x0804,
            target: 0x0801
        })
    );

    // asm! macro with .org
    let asm_res = crate::asm!(0x0800, ".org $2000\n rts").unwrap();
    assert_eq!(asm_res.addr, 0x2000);
    assert_eq!(asm_res.data, vec![0x60]);
}

#[test]
fn test_align_directive() {
    let st = SymbolTable::new();

    // unaligned padding
    let src1 = concat!(
        "lda #1\n",
        ".align 4\n",
        "rts\n"
    );
    let ai1 = preprocess_and_parse(src1, &st);
    let res1 = Assembler::new().assemble(0x0800, &ai1).unwrap();
    // 0x0800: lda #1 (a9 01 - 2 bytes)
    // pad to 0x0804: 2 zeroes
    // 0x0804: rts
    assert_eq!(res1.data, vec![0xa9, 0x01, 0x00, 0x00, 0x60]);

    // unaligned padding with custom fill
    let src2 = concat!(
        "lda #1\n",
        ".align 4, $ea\n",
        "rts\n"
    );
    let ai2 = preprocess_and_parse(src2, &st);
    let res2 = Assembler::new().assemble(0x0800, &ai2).unwrap();
    assert_eq!(res2.data, vec![0xa9, 0x01, 0xea, 0xea, 0x60]);

    // already aligned (0 bytes emitted)
    let src3 = concat!(
        ".align 256\n",
        "rts\n"
    );
    let ai3 = preprocess_and_parse(src3, &st);
    let res3 = Assembler::new().assemble(0x0800, &ai3).unwrap();
    assert_eq!(res3.data, vec![0x60]);

    // error on align 0
    let ai_err = preprocess_and_parse(".align 0", &st);
    let res_err = Assembler::new().assemble(0x0800, &ai_err);
    assert_eq!(
        res_err,
        Err(crate::LdastaError::InvalidAlignment {
            pc: 0x0800,
            boundary: 0
        })
    );

    // error on align fill > 255
    let ai_fill_err = preprocess_and_parse(".align 4, 300", &st);
    let res_fill_err = Assembler::new().assemble(0x0800, &ai_fill_err);
    assert_eq!(
        res_fill_err,
        Err(crate::LdastaError::ByteOutOfRange {
            pc: 0x0800,
            value: 300
        })
    );

    // asm! macro
    let asm_res = crate::asm!(0x0801, ".align 4, $00\n rts").unwrap();
    assert_eq!(asm_res.data, vec![0x00, 0x00, 0x00, 0x60]);
}

#[test]
fn test_assert_directive() {
    let st = SymbolTable::new();

    // Passing assertion with forward-referenced label
    let src_pass = concat!(
        "start:\n",
        "    .assert >* == >target, \"page crossing\"\n",
        "    .assert (* - start) <= 128\n",
        "    lda #1\n",
        "    rts\n",
        "target = $0850\n"
    );
    let ai_pass = preprocess_and_parse(src_pass, &st);
    let res_pass = Assembler::new().assemble(0x0800, &ai_pass).unwrap();
    assert_eq!(res_pass.data, vec![0xa9, 0x01, 0x60]);

    // Failing assertion with custom message
    let src_fail_msg = concat!(
        "start:\n",
        "    .assert >* == >target, \"page crossing\"\n",
        "    rts\n",
        "target = $0900\n"
    );
    let ai_fail_msg = preprocess_and_parse(src_fail_msg, &st);
    let res_fail_msg = Assembler::new().assemble(0x0800, &ai_fail_msg);
    assert_eq!(
        res_fail_msg,
        Err(crate::LdastaError::AssertionFailed {
            pc: 0x0800,
            msg: "page crossing".to_string()
        })
    );

    // Failing assertion with default message
    let src_fail_def = concat!(
        "start:\n",
        "    .res 130\n",
        "    .assert (* - start) <= 128\n"
    );
    let ai_fail_def = preprocess_and_parse(src_fail_def, &st);
    let res_fail_def = Assembler::new().assemble(0x0800, &ai_fail_def);
    assert_eq!(
        res_fail_def,
        Err(crate::LdastaError::AssertionFailed {
            pc: 0x0882,
            msg: "Assertion failed: 130 <= 128".to_string()
        })
    );

    // Comparison operators in assertions
    let op_src = concat!(
        ".assert 5 == 5\n",
        ".assert 5 != 6\n",
        ".assert 4 < 5\n",
        ".assert 5 <= 5\n",
        ".assert 6 > 5\n",
        ".assert 5 >= 5\n"
    );
    let ai_ops = preprocess_and_parse(op_src, &st);
    assert!(Assembler::new().assemble(0x0800, &ai_ops).is_ok());

    // asm! macro
    let asm_res = crate::asm!(0x0800, ".assert 10 > 5\n rts").unwrap();
    assert_eq!(asm_res.data, vec![0x60]);
}

#[test]
fn test_width_hints_parsing_and_self_modifying() {
    let st = SymbolTable::new();

    // lda.w $0000 -> [0xad, 0x00, 0x00]
    let ai1 = preprocess_and_parse("lda.w $0000\n rts", &st);
    let res1 = Assembler::new().assemble(0x0800, &ai1).unwrap();
    assert_eq!(res1.data, vec![0xad, 0x00, 0x00, 0x60]);

    // sta.w $00,x -> [0x9d, 0x00, 0x00]
    let ai2 = preprocess_and_parse("sta.w $00,x\n rts", &st);
    let res2 = Assembler::new().assemble(0x0800, &ai2).unwrap();
    assert_eq!(res2.data, vec![0x9d, 0x00, 0x00, 0x60]);

    // lda.w $05,y -> [0xb9, 0x05, 0x00]
    let ai3 = preprocess_and_parse("lda.w $05,y\n rts", &st);
    let res3 = Assembler::new().assemble(0x0800, &ai3).unwrap();
    assert_eq!(res3.data, vec![0xb9, 0x05, 0x00, 0x60]);

    // ldx.w $10,y -> [0xbe, 0x10, 0x00]
    let ai4 = preprocess_and_parse("ldx.w $10,y\n rts", &st);
    let res4 = Assembler::new().assemble(0x0800, &ai4).unwrap();
    assert_eq!(res4.data, vec![0xbe, 0x10, 0x00, 0x60]);

    // Case-insensitivity: LDA.W $00
    let ai5 = preprocess_and_parse("LDA.W $00\n RTS", &st);
    let res5 = Assembler::new().assemble(0x0800, &ai5).unwrap();
    assert_eq!(res5.data, vec![0xad, 0x00, 0x00, 0x60]);

    // ldx.z zp,y -> [0xb6, 0x02]
    let mut st_zp = SymbolTable::new();
    st_zp.set_label("zp", 0x02);
    let ai6 = preprocess_and_parse("ldx.z zp,y\n rts", &st_zp);
    let res6 = Assembler::new().with_values(&st_zp).assemble(0x0800, &ai6).unwrap();
    assert_eq!(res6.data, vec![0xb6, 0x02, 0x60]);

    // asm! macro support
    let asm_res = crate::asm!(0x0800, "lda.w $00\n rts").unwrap();
    assert_eq!(asm_res.data, vec![0xad, 0x00, 0x00, 0x60]);
}

#[test]
fn test_width_hints_forward_ref_stability() {
    let st = SymbolTable::new();

    // Forward-referenced zero-page label stability
    let src = concat!(
        "start:\n",
        "    lda.z fwd_zp\n",
        "    rts\n",
        "fwd_zp = $42\n"
    );
    let ai = preprocess_and_parse(src, &st);
    let res = Assembler::new().assemble(0x0800, &ai).unwrap();
    assert_eq!(res.data, vec![0xa5, 0x42, 0x60]);

    // Forward-referenced zero-page label landing >= $0100 returns ByteOutOfRange on final pass
    let src_err = concat!(
        "start:\n",
        "    lda.z fwd_zp\n",
        "    rts\n",
        "fwd_zp = $0200\n"
    );
    let ai_err = preprocess_and_parse(src_err, &st);
    let res_err = Assembler::new().assemble(0x0800, &ai_err);
    assert_eq!(
        res_err,
        Err(crate::LdastaError::ByteOutOfRange {
            pc: 0x0800,
            value: 0x0200,
        })
    );
}

#[test]
fn test_width_hints_invalid_combinations() {
    let st = SymbolTable::new();

    // inx.z -> InvalidAddressingMode (Implicit with .z)
    let ai1 = preprocess_and_parse("inx.z", &st);
    assert_eq!(
        Assembler::new().assemble(0x0800, &ai1),
        Err(crate::LdastaError::InvalidAddressingMode)
    );

    // inx.w -> InvalidAddressingMode (Implicit with .w)
    let ai1w = preprocess_and_parse("inx.w", &st);
    assert_eq!(
        Assembler::new().assemble(0x0800, &ai1w),
        Err(crate::LdastaError::InvalidAddressingMode)
    );

    // lda.w #$10 -> InvalidAddressingMode (Immediate with .w)
    let ai2 = preprocess_and_parse("lda.w #$10", &st);
    assert_eq!(
        Assembler::new().assemble(0x0800, &ai2),
        Err(crate::LdastaError::InvalidAddressingMode)
    );

    // lda.z #$10 -> InvalidAddressingMode (Immediate with .z)
    let ai2z = preprocess_and_parse("lda.z #$10", &st);
    assert_eq!(
        Assembler::new().assemble(0x0800, &ai2z),
        Err(crate::LdastaError::InvalidAddressingMode)
    );

    // bne.w target -> InvalidAddressingMode (Relative branch with .w)
    let ai3 = preprocess_and_parse("bne.w target\n target: rts", &st);
    assert_eq!(
        Assembler::new().assemble(0x0800, &ai3),
        Err(crate::LdastaError::InvalidAddressingMode)
    );

    // bne.z target -> InvalidAddressingMode (Relative branch with .z)
    let ai3z = preprocess_and_parse("bne.z target\n target: rts", &st);
    assert_eq!(
        Assembler::new().assemble(0x0800, &ai3z),
        Err(crate::LdastaError::InvalidAddressingMode)
    );

    // lda.z ($10),y -> InvalidAddressingMode (IndirectIndexed with .z)
    let ai4 = preprocess_and_parse("lda.z ($10),y", &st);
    assert_eq!(
        Assembler::new().assemble(0x0800, &ai4),
        Err(crate::LdastaError::InvalidAddressingMode)
    );

    // jmp.z $0010 -> InvalidAddressingMode (JMP has no ZP mode)
    let ai5 = preprocess_and_parse("jmp.z $0010", &st);
    assert_eq!(
        Assembler::new().assemble(0x0800, &ai5),
        Err(crate::LdastaError::InvalidAddressingMode)
    );

    // stx.w $10,y -> InvalidAddressingMode (STX has no ABY mode)
    let ai6 = preprocess_and_parse("stx.w $10,y", &st);
    assert_eq!(
        Assembler::new().assemble(0x0800, &ai6),
        Err(crate::LdastaError::InvalidAddressingMode)
    );

    // sta.z $10,y -> InvalidAddressingMode (STA has no ZPY mode)
    let ai7 = preprocess_and_parse("sta.z $10,y", &st);
    assert_eq!(
        Assembler::new().assemble(0x0800, &ai7),
        Err(crate::LdastaError::InvalidAddressingMode)
    );
}

#[test]
fn test_undefined_symbol_errors() {
    let st = SymbolTable::new();

    let cases = [
        ("lda missing\n rts", "missing"),
        ("lda #missing\n rts", "missing"),
        ("bne missing\n rts", "missing"),
        ("lda.z missing\n rts", "missing"),
        ("lda.w missing\n rts", "missing"),
        ("lda (missing),y\n rts", "missing"),
        ("jmp (missing)", "missing"),
        (".byt missing", "missing"),
        (".dsw missing", "missing"),
        (".res missing", "missing"),
        (".res 4, missing", "missing"),
        (".org missing\n rts", "missing"),
        (".align missing\n rts", "missing"),
        (".align 4, missing\n rts", "missing"),
        (".assert missing == 0\n rts", "missing"),
        ("foo = missing + 1\n rts", "missing"),
        ("a = b + 1\n b = a + 1\n rts", "b"),
    ];

    for (src, expected_sym) in cases {
        let ai = preprocess_and_parse(src, &st);
        let res = Assembler::new().assemble(0x0800, &ai);
        assert_eq!(
            res,
            Err(crate::LdastaError::LabelNotFound(expected_sym.to_string())),
            "expected LabelNotFound({:?}) for:\n{}",
            expected_sym,
            src
        );
    }
}

#[test]
fn test_forward_references_avoid_zero_placeholder_traps() {
    let st = SymbolTable::new();

    // Division by a forward-defined constant must not fail with DivisionByZero on pass 0
    let div_src = concat!("lda #(100 / divisor)\n", "rts\n", "divisor = 5\n");
    let div_res = Assembler::new()
        .assemble(0x0800, &preprocess_and_parse(div_src, &st))
        .unwrap();
    assert_eq!(div_res.data, vec![0xa9, 20, 0x60]);

    // .align with forward-defined boundary and fill must not fail with InvalidAlignment on pass 0
    let align_src = concat!(
        "lda #1\n",
        ".align page_align, fill_byte\n",
        "rts\n",
        "page_align = 4\n",
        "fill_byte = $ea\n"
    );
    let align_res = Assembler::new()
        .assemble(0x0800, &preprocess_and_parse(align_src, &st))
        .unwrap();
    assert_eq!(align_res.data, vec![0xa9, 0x01, 0xea, 0xea, 0x60]);

    // .org with forward-defined target (mid-program and at start) must not fail with OriginBackwards on pass 0
    let org_mid_src = concat!(
        "lda #1\n",
        ".org table_addr\n",
        "table:\n",
        ".byt $42\n",
        "table_addr = $0805\n"
    );
    let org_mid_res = Assembler::new()
        .assemble(0x0800, &preprocess_and_parse(org_mid_src, &st))
        .unwrap();
    assert_eq!(org_mid_res.addr, 0x0800);
    assert_eq!(org_mid_res.data, vec![0xa9, 0x01, 0x00, 0x00, 0x00, 0x42]);
    assert_eq!(org_mid_res.symbols.get("table"), Some(&0x0805));

    let org_start_src = concat!(
        ".org start_addr\n",
        "entry:\n",
        "lda #$10\n",
        "rts\n",
        "start_addr = $c000\n"
    );
    let org_start_res = Assembler::new()
        .assemble(0x0800, &preprocess_and_parse(org_start_src, &st))
        .unwrap();
    assert_eq!(org_start_res.addr, 0xc000);
    assert_eq!(org_start_res.data, vec![0xa9, 0x10, 0x60]);
    assert_eq!(org_start_res.symbols.get("entry"), Some(&0xc000));

    // .byt with forward difference must not fail with ByteOutOfRange on pass 0
    let byt_src = concat!("start:\n", ".byt end - start\n", "lda #$42\n", "end:\n");
    let byt_res = Assembler::new()
        .assemble(0x0800, &preprocess_and_parse(byt_src, &st))
        .unwrap();
    assert_eq!(byt_res.data, vec![0x03, 0xa9, 0x42]);

    // .res with forward end address must not emit ~64KB on pass 0
    let res_src = concat!(
        "lda #1\n",
        ".res end_addr - *, $ea\n",
        "rts\n",
        "end_addr = $0806\n"
    );
    let res_out = Assembler::new()
        .assemble(0x0800, &preprocess_and_parse(res_src, &st))
        .unwrap();
    assert_eq!(res_out.data, vec![0xa9, 0x01, 0xea, 0xea, 0xea, 0xea, 0x60]);

    // Multi-hop chained forward assignments and ZP shrink convergence
    let chain_src = concat!(
        "jmp after\n",
        "lda a\n",
        "after:\n",
        "rts\n",
        "a = b + 1\n",
        "b = c + 1\n",
        "c = $10\n"
    );
    let chain_res = Assembler::new()
        .assemble(0x0800, &preprocess_and_parse(chain_src, &st))
        .unwrap();
    // jmp $0805 (4c 05 08), lda $12 (a5 12), rts (60)
    assert_eq!(chain_res.data, vec![0x4c, 0x05, 0x08, 0xa5, 0x12, 0x60]);
    assert_eq!(chain_res.symbols.get("after"), Some(&0x0805));

    // Forward ZP shrink bringing a relative branch into range (delta 128 -> 127)
    let branch_ok_src = concat!(
        "beq target\n",
        "lda fwd_zp\n",
        ".res 125\n",
        "target:\n",
        "rts\n",
        "fwd_zp = $10\n"
    );
    let branch_ok_res = Assembler::new()
        .assemble(0x0800, &preprocess_and_parse(branch_ok_src, &st))
        .unwrap();
    assert_eq!(&branch_ok_res.data[0..4], &[0xf0, 127, 0xa5, 0x10]);

    // Truly out-of-range relative branch still errors with BranchOutOfRange
    let branch_err_src = concat!("beq target\n", ".res 128\n", "target:\n", "rts\n");
    let branch_err = Assembler::new().assemble(0x0800, &preprocess_and_parse(branch_err_src, &st));
    assert_eq!(
        branch_err,
        Err(crate::LdastaError::BranchOutOfRange {
            pc: 0x0801,
            delta: 128,
        })
    );
}

#[test]
fn test_nested_and_sibling_scopes_no_collision() {
    let st = SymbolTable::new();
    let src = concat!(
        ".(\n",
        "    lda bar\n",
        "    .(\n",
        "        lda bar\n",
        "        rts\n",
        "    bar:\n",
        "        .byt $22\n",
        "    .)\n",
        "bar:\n",
        "    .byt $11\n",
        ".)\n",
        ".(\n",
        "    lda bar\n",
        "    rts\n",
        "bar:\n",
        "    .byt $33\n",
        ".)\n",
    );

    let items = preprocess_and_parse(src, &st);
    let chunk = Assembler::new().assemble(0x0800, &items).unwrap();

    // Layout:
    // $0800: lda $0808 (s0::bar)       -> ad 08 08
    // $0803: lda $0807 (s0::s1::bar)   -> ad 07 08
    // $0806: rts                       -> 60
    // $0807: s0::s1::bar: .byt $22     -> 22
    // $0808: s0::bar: .byt $11         -> 11
    // $0809: lda $080d (s2::bar)       -> ad 0d 08
    // $080c: rts                       -> 60
    // $080d: s2::bar: .byt $33         -> 33
    assert_eq!(
        chunk.data,
        vec![
            0xad, 0x08, 0x08,
            0xad, 0x07, 0x08,
            0x60,
            0x22,
            0x11,
            0xad, 0x0d, 0x08,
            0x60,
            0x33,
        ]
    );

    // Inner-only label is not visible in outer scope
    let leak_src = concat!(".(\n", "inner_only:\n", "    nop\n", ".)\n", "    jmp inner_only\n");
    let leak_err = Assembler::new().assemble(0x0800, &preprocess_and_parse(leak_src, &st));
    assert_eq!(
        leak_err,
        Err(crate::LdastaError::LabelNotFound("inner_only".to_string()))
    );
}

#[test]
fn test_parent_scope_at_references_and_definitions() {
    let st = SymbolTable::new();
    let src = concat!(
        "foo:\n",
        "    inx\n",
        "    jsr exported_fn\n",
        ".(\n",
        "foo:\n",
        "    inx\n",
        "    .(\n",
        "    foo:\n",
        "        inx\n",
        "        jsr @@foo\n",
        "        jsr @foo\n",
        "        jsr foo\n",
        "        @wop = 3\n",
        "        @@root_const = 7\n",
        "        @@exported_fn:\n",
        "        rts\n",
        "        .assert @wop == 3\n",
        "        .assert @@root_const == 7\n",
        "    .)\n",
        "    lda #wop\n",
        ".)\n",
        "    lda #root_const\n",
    );

    let items = preprocess_and_parse(src, &st);
    let chunk = Assembler::new().assemble(0x0800, &items).unwrap();

    // $0800: foo (root): inx (e8)
    // $0801: jsr exported_fn ($080f) (20 0f 08)
    // $0804: s0::foo: inx (e8)
    // $0805: s0::s1::foo: inx (e8)
    // $0806: jsr @@foo ($0800) (20 00 08)
    // $0809: jsr @foo ($0804) (20 04 08)
    // $080c: jsr foo ($0805) (20 05 08)
    // $080f: exported_fn (root): rts (60)
    // $0810: lda #wop (3) (a9 03)
    // $0812: lda #root_const (7) (a9 07)
    assert_eq!(
        chunk.data,
        vec![
            0xe8,
            0x20, 0x0f, 0x08,
            0xe8,
            0xe8,
            0x20, 0x00, 0x08,
            0x20, 0x04, 0x08,
            0x20, 0x05, 0x08,
            0x60,
            0xa9, 0x03,
            0xa9, 0x07,
        ]
    );
    assert_eq!(chunk.symbols.get("foo"), Some(&0x0800));
    assert_eq!(chunk.symbols.get("exported_fn"), Some(&0x080f));
    assert_eq!(chunk.symbols.get("root_const"), Some(&0x0007));

    // wop was defined into enclosing scope (s0), not root
    let wop_not_root_src = concat!(".(\n", "    .(\n", "        @wop = 3\n", "    .)\n", ".)\n", "lda #wop\n");
    let wop_err = Assembler::new().assemble(0x0800, &preprocess_and_parse(wop_not_root_src, &st));
    assert_eq!(
        wop_err,
        Err(crate::LdastaError::LabelNotFound("wop".to_string()))
    );

    // @sym looks up strictly at target scope (depth - 1) and does not walk further outward
    let strict_parent_src = concat!(
        "root_only = $42\n",
        ".(\n",
        "    .(\n",
        "        lda #@root_only\n",
        "    .)\n",
        ".)\n",
    );
    let strict_err =
        Assembler::new().assemble(0x0800, &preprocess_and_parse(strict_parent_src, &st));
    assert_eq!(
        strict_err,
        Err(crate::LdastaError::LabelNotFound("@root_only".to_string()))
    );

    // Unqualified and @@ references both find root_only from depth 2
    let ok_parent_src = concat!(
        "root_only = $42\n",
        ".(\n",
        "    .(\n",
        "        lda #root_only\n",
        "        lda #@@root_only\n",
        "    .)\n",
        ".)\n",
    );
    let ok_parent = Assembler::new()
        .assemble(0x0800, &preprocess_and_parse(ok_parent_src, &st))
        .unwrap();
    assert_eq!(ok_parent.data, vec![0xa9, 0x42, 0xa9, 0x42]);
}

#[test]
fn test_forward_referenced_inner_shadowing() {
    let st = SymbolTable::new();
    let src = concat!(
        "bar = $1234\n",
        ".(\n",
        "    lda bar\n",
        "    rts\n",
        "bar:\n",
        "    inx\n",
        ".)\n",
        "    lda bar\n",
    );
    let items = preprocess_and_parse(src, &st);

    // Verify pass 0 itself does NOT leak to outer bar = $1234
    let mut asm_p0 = Assembler::new();
    asm_p0.reset_scopes();
    asm_p0.prescan_items(&items).unwrap();
    asm_p0.reset_scopes();
    let pass0_bytes = asm_p0.assemble_items_pass(0x0800, &items, 0).unwrap();
    // On pass 0, inner `lda bar` must emit placeholder $0000 (NOT $1234),
    // while outer `lda bar` after `.)` binds to $1234.
    assert_eq!(
        pass0_bytes,
        vec![0xad, 0x00, 0x00, 0x60, 0xe8, 0xad, 0x34, 0x12]
    );

    // Full assembly resolves inner `lda bar` to $0804 and outer `lda bar` to $1234
    let chunk = Assembler::new().assemble(0x0800, &items).unwrap();
    assert_eq!(
        chunk.data,
        vec![0xad, 0x04, 0x08, 0x60, 0xe8, 0xad, 0x34, 0x12]
    );

    // Outer ABS shadowed by forward inner ZP constant shrinks cleanly without leaking $1234
    let zp_shadow_src = concat!(
        "bar = $1234\n",
        ".(\n",
        "    lda bar\n",
        "    rts\n",
        "    bar = $20\n",
        ".)\n",
        "    lda bar\n",
    );
    let zp_chunk = Assembler::new()
        .assemble(0x0800, &preprocess_and_parse(zp_shadow_src, &st))
        .unwrap();
    assert_eq!(zp_chunk.data, vec![0xa5, 0x20, 0x60, 0xad, 0x34, 0x12]);

    // Outer ZP shadowed by forward inner label at $0804 never shrinks to outer ZP
    let abs_shadow_src = concat!(
        "bar = $10\n",
        ".(\n",
        "    lda bar\n",
        "    rts\n",
        "bar:\n",
        "    inx\n",
        ".)\n",
        "    lda bar\n",
    );
    let abs_chunk = Assembler::new()
        .assemble(0x0800, &preprocess_and_parse(abs_shadow_src, &st))
        .unwrap();
    assert_eq!(abs_chunk.data, vec![0xad, 0x04, 0x08, 0x60, 0xe8, 0xa5, 0x10]);
}

#[test]
fn test_scope_errors_and_display() {
    let st = SymbolTable::new();

    // UnclosedScope
    let unclosed = Assembler::new().assemble(0x0800, &preprocess_and_parse(".(\n nop", &st));
    assert_eq!(unclosed, Err(crate::LdastaError::UnclosedScope));
    assert_eq!(
        crate::LdastaError::UnclosedScope.to_string(),
        "Unclosed '.(' scope at end of input"
    );

    let nested_unclosed =
        Assembler::new().assemble(0x0800, &preprocess_and_parse(".(\n .(\n nop\n .)", &st));
    assert_eq!(nested_unclosed, Err(crate::LdastaError::UnclosedScope));

    // UnexpectedScopeClose
    let unexpected = Assembler::new().assemble(0x0800, &preprocess_and_parse(".)", &st));
    assert_eq!(unexpected, Err(crate::LdastaError::UnexpectedScopeClose));
    assert_eq!(
        crate::LdastaError::UnexpectedScopeClose.to_string(),
        "Unexpected '.)' with no matching '.('"
    );

    let extra_close =
        Assembler::new().assemble(0x0800, &preprocess_and_parse(".(\n nop\n .)\n .)", &st));
    assert_eq!(extra_close, Err(crate::LdastaError::UnexpectedScopeClose));

    // ScopeUnderflow in expression, label, and assignment
    let underflow_expr =
        Assembler::new().assemble(0x0800, &preprocess_and_parse("lda @foo", &st));
    assert_eq!(
        underflow_expr,
        Err(crate::LdastaError::ScopeUnderflow {
            symbol: "@foo".to_string(),
            levels: 1,
            depth: 0,
        })
    );
    assert_eq!(
        underflow_expr.unwrap_err().to_string(),
        "Symbol '@foo' traverses 1 parent scopes, but current scope depth is 0"
    );

    let underflow_nested = Assembler::new().assemble(
        0x0800,
        &preprocess_and_parse(".(\n jsr @@foo\n .)", &st),
    );
    assert_eq!(
        underflow_nested,
        Err(crate::LdastaError::ScopeUnderflow {
            symbol: "@@foo".to_string(),
            levels: 2,
            depth: 1,
        })
    );

    let underflow_label =
        Assembler::new().assemble(0x0800, &preprocess_and_parse("@bad:\n rts", &st));
    assert_eq!(
        underflow_label,
        Err(crate::LdastaError::ScopeUnderflow {
            symbol: "@bad".to_string(),
            levels: 1,
            depth: 0,
        })
    );

    let underflow_assign = Assembler::new().assemble(
        0x0800,
        &preprocess_and_parse(".(\n @@bad = 1\n .)", &st),
    );
    assert_eq!(
        underflow_assign,
        Err(crate::LdastaError::ScopeUnderflow {
            symbol: "@@bad".to_string(),
            levels: 2,
            depth: 1,
        })
    );

    // DuplicateLabel at root, within a scope, and via @ into parent scope
    let dup_root =
        Assembler::new().assemble(0x0800, &preprocess_and_parse("dup:\n nop\n dup:\n rts", &st));
    assert_eq!(
        dup_root,
        Err(crate::LdastaError::DuplicateLabel {
            name: "dup".to_string(),
        })
    );
    assert_eq!(
        dup_root.unwrap_err().to_string(),
        "Duplicate label 'dup' in the same scope"
    );

    let dup_inner = Assembler::new().assemble(
        0x0800,
        &preprocess_and_parse(".(\n dup:\n nop\n dup:\n rts\n .)", &st),
    );
    assert_eq!(
        dup_inner,
        Err(crate::LdastaError::DuplicateLabel {
            name: "dup".to_string(),
        })
    );

    let dup_via_at = Assembler::new().assemble(
        0x0800,
        &preprocess_and_parse("dup:\n nop\n .(\n @dup:\n rts\n .)", &st),
    );
    assert_eq!(
        dup_via_at,
        Err(crate::LdastaError::DuplicateLabel {
            name: "dup".to_string(),
        })
    );

    // Constant reassignment in the same scope remains allowed
    let reassign = Assembler::new()
        .assemble(
            0x0800,
            &preprocess_and_parse("c = 1\n lda #c\n c = 2\n lda #c\n", &st),
        )
        .unwrap();
    assert_eq!(reassign.data, vec![0xa9, 0x01, 0xa9, 0x02]);
}

fn hexchars(src: &[u8]) -> String {
    src.iter()
        .map(|b| format!("{:02X} ", b))
        .collect::<String>()
}
