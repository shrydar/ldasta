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

    let ai = preprocess_and_parse(src, &st).unwrap();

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
    let ai = preprocess_and_parse(&src, &st).unwrap();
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
    let ai_lo = preprocess_and_parse("lda#<$1234", &st).unwrap();
    let assembled_lo = Assembler::new().assemble(0x0800, &ai_lo).unwrap();

    let ai_expected_lo = preprocess_and_parse("lda#$34", &st).unwrap();
    let assembled_expected_lo = Assembler::new().assemble(0x0800, &ai_expected_lo).unwrap();

    assert_eq!(assembled_lo.data, assembled_expected_lo.data);
    assert_eq!(assembled_lo.data, vec![0xa9, 0x34]);

    // > should evaluate to the high byte ($12)
    let ai_hi = preprocess_and_parse("lda#>$1234", &st).unwrap();
    let assembled_hi = Assembler::new().assemble(0x0800, &ai_hi).unwrap();

    let ai_expected_hi = preprocess_and_parse("lda#$12", &st).unwrap();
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
    let ai = preprocess_and_parse(src, &st).unwrap();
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
    let ai_bin = preprocess_and_parse("lda #%10100101\n ldx #%1100_1010", &st).unwrap();
    let res_bin = Assembler::new().assemble(0x0800, &ai_bin).unwrap();
    assert_eq!(res_bin.data, vec![0xa9, 0xa5, 0xa2, 0xca]);

    // Operators and precedence
    let ai_ops = preprocess_and_parse("lda #(2 + 3 * 4)\n ldx #(1 + 2 << 3)", &st).unwrap();
    let res_ops = Assembler::new().assemble(0x0800, &ai_ops).unwrap();
    assert_eq!(res_ops.data, vec![0xa9, 14, 0xa2, 24]);

    // Disambiguation of * and %
    let ai_dis = preprocess_and_parse("lda #(%1010 % 3)\n ldx #(%1100 & %1010)", &st).unwrap();
    let res_dis = Assembler::new().assemble(0x0800, &ai_dis).unwrap();
    assert_eq!(res_dis.data, vec![0xa9, 1, 0xa2, 8]);

    // Current PC * in instructions
    let ai_pc = preprocess_and_parse("jmp *+4\n rts", &st).unwrap();
    let res_pc = Assembler::new().assemble(0x0800, &ai_pc).unwrap();
    assert_eq!(res_pc.data, vec![0x4c, 0x04, 0x08, 0x60]);

    // Indirect JMP
    let ai_jmp = preprocess_and_parse("jmp ($ac00)", &st).unwrap();
    let res_jmp = Assembler::new().assemble(0x0800, &ai_jmp).unwrap();
    assert_eq!(res_jmp.data, vec![0x6c, 0x00, 0xac]);

    // Invalid indirect addressing
    let ai_inv = preprocess_and_parse("lda ($ac00)", &st).unwrap();
    let res_inv = Assembler::new().assemble(0x0800, &ai_inv).unwrap_err();
    assert_eq!(res_inv.kind, crate::LdastaErrorKind::InvalidAddressingMode);

    // Division by zero in assembler
    let ai_div = preprocess_and_parse("lda #10 / 0", &st).unwrap();
    let res_div = Assembler::new().assemble(0x0800, &ai_div).unwrap_err();
    assert_eq!(res_div.kind, crate::LdastaErrorKind::DivisionByZero);

    // asm! macro tests
    let asm_res = crate::asm!(0x0800, "jmp ($ac00)").unwrap();
    assert_eq!(asm_res.data, vec![0x6c, 0x00, 0xac]);

    let asm_math = crate::asm!(0x0800, "lda #(val >> 4) & %00001111", val = 0x5a).unwrap();
    assert_eq!(asm_math.data, vec![0xa9, 0x05]);
}

#[test]
fn test_byte_directive() {
    let st = SymbolTable::new();
    let src = concat!("label = $1234\n", ".byt $04, 3, <label, >label\n");
    let ai = preprocess_and_parse(src, &st).unwrap();
    let assembled = Assembler::new().assemble(0x0800, &ai).unwrap();
    assert_eq!(assembled.data, vec![0x04, 0x03, 0x34, 0x12]);

    // Out-of-range (> 255) error handling
    let src_err = ".byt $04, 300\n";
    let ai_err = preprocess_and_parse(src_err, &st).unwrap();
    let res_err = Assembler::new().assemble(0x0800, &ai_err).unwrap_err();
    assert_eq!(
        res_err.kind,
        crate::LdastaErrorKind::ByteOutOfRange {
            pc: 0x0801,
            value: 300
        }
    );

    // asm! macro
    let asm_res = crate::asm!(0x0800, ".byt 1, 2, 3").unwrap();
    assert_eq!(asm_res.data, vec![1, 2, 3]);
}

#[test]
fn test_res_directive() {
    let st = SymbolTable::new();

    // .res with fill byte
    let ai1 = preprocess_and_parse(".res 4, $80", &st).unwrap();
    let res1 = Assembler::new().assemble(0x0800, &ai1).unwrap();
    assert_eq!(res1.data, vec![0x80, 0x80, 0x80, 0x80]);

    // .res without fill byte (default 0)
    let ai2 = preprocess_and_parse(".res 3", &st).unwrap();
    let res2 = Assembler::new().assemble(0x0800, &ai2).unwrap();
    assert_eq!(res2.data, vec![0, 0, 0]);

    // .res *-relative count
    let src3 = concat!("lda #1\n", "lda #2\n", ".res $0810 - *, $ea\n", "rts\n");
    let ai3 = preprocess_and_parse(src3, &st).unwrap();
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
    let ai_err = preprocess_and_parse(".res 4, 300", &st).unwrap();
    let res_err = Assembler::new().assemble(0x0800, &ai_err).unwrap_err();
    assert_eq!(
        res_err.kind,
        crate::LdastaErrorKind::ByteOutOfRange {
            pc: 0x0800,
            value: 300
        }
    );

    // asm! macro
    let asm_res = crate::asm!(0x0800, ".res 2, $ff").unwrap();
    assert_eq!(asm_res.data, vec![0xff, 0xff]);
}

#[test]
fn test_org_directive() {
    let st = SymbolTable::new();

    // .org $c000 at start of program (setting chunk.addr without zero-padding from sa)
    let ai1 = preprocess_and_parse(".org $c000\n lda #$10\n rts", &st).unwrap();
    let res1 = Assembler::new().assemble(0x0800, &ai1).unwrap();
    assert_eq!(res1.addr, 0xc000);
    assert_eq!(res1.data, vec![0xa9, 0x10, 0x60]);

    // mid-program forward jump (zero-padding the gap)
    let src2 = concat!("lda #1\n", ".org $0805\n", "rts\n");
    let ai2 = preprocess_and_parse(src2, &st).unwrap();
    let res2 = Assembler::new().assemble(0x0800, &ai2).unwrap();
    assert_eq!(res2.addr, 0x0800);
    assert_eq!(res2.data, vec![0xa9, 0x01, 0x00, 0x00, 0x00, 0x60]);

    // backwards jump returning OriginBackwards
    let src3 = concat!("lda #1\n", "lda #2\n", ".org $0801\n");
    let ai3 = preprocess_and_parse(src3, &st).unwrap();
    let res3 = Assembler::new().assemble(0x0800, &ai3).unwrap_err();
    assert_eq!(
        res3.kind,
        crate::LdastaErrorKind::OriginBackwards {
            pc: 0x0804,
            target: 0x0801
        }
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
    let src1 = concat!("lda #1\n", ".align 4\n", "rts\n");
    let ai1 = preprocess_and_parse(src1, &st).unwrap();
    let res1 = Assembler::new().assemble(0x0800, &ai1).unwrap();
    // 0x0800: lda #1 (a9 01 - 2 bytes)
    // pad to 0x0804: 2 zeroes
    // 0x0804: rts
    assert_eq!(res1.data, vec![0xa9, 0x01, 0x00, 0x00, 0x60]);

    // unaligned padding with custom fill
    let src2 = concat!("lda #1\n", ".align 4, $ea\n", "rts\n");
    let ai2 = preprocess_and_parse(src2, &st).unwrap();
    let res2 = Assembler::new().assemble(0x0800, &ai2).unwrap();
    assert_eq!(res2.data, vec![0xa9, 0x01, 0xea, 0xea, 0x60]);

    // already aligned (0 bytes emitted)
    let src3 = concat!(".align 256\n", "rts\n");
    let ai3 = preprocess_and_parse(src3, &st).unwrap();
    let res3 = Assembler::new().assemble(0x0800, &ai3).unwrap();
    assert_eq!(res3.data, vec![0x60]);

    // error on align 0
    let ai_err = preprocess_and_parse(".align 0", &st).unwrap();
    let res_err = Assembler::new().assemble(0x0800, &ai_err).unwrap_err();
    assert_eq!(
        res_err.kind,
        crate::LdastaErrorKind::InvalidAlignment {
            pc: 0x0800,
            boundary: 0
        }
    );

    // error on align fill > 255
    let ai_fill_err = preprocess_and_parse(".align 4, 300", &st).unwrap();
    let res_fill_err = Assembler::new().assemble(0x0800, &ai_fill_err).unwrap_err();
    assert_eq!(
        res_fill_err.kind,
        crate::LdastaErrorKind::ByteOutOfRange {
            pc: 0x0800,
            value: 300
        }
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
    let ai_pass = preprocess_and_parse(src_pass, &st).unwrap();
    let res_pass = Assembler::new().assemble(0x0800, &ai_pass).unwrap();
    assert_eq!(res_pass.data, vec![0xa9, 0x01, 0x60]);

    // Failing assertion with custom message
    let src_fail_msg = concat!(
        "start:\n",
        "    .assert >* == >target, \"page crossing\"\n",
        "    rts\n",
        "target = $0900\n"
    );
    let ai_fail_msg = preprocess_and_parse(src_fail_msg, &st).unwrap();
    let res_fail_msg = Assembler::new().assemble(0x0800, &ai_fail_msg).unwrap_err();
    assert_eq!(
        res_fail_msg.kind,
        crate::LdastaErrorKind::AssertionFailed {
            pc: 0x0800,
            msg: "page crossing".to_string()
        }
    );

    // Failing assertion with default message
    let src_fail_def = concat!(
        "start:\n",
        "    .res 130\n",
        "    .assert (* - start) <= 128\n"
    );
    let ai_fail_def = preprocess_and_parse(src_fail_def, &st).unwrap();
    let res_fail_def = Assembler::new().assemble(0x0800, &ai_fail_def).unwrap_err();
    assert_eq!(
        res_fail_def.kind,
        crate::LdastaErrorKind::AssertionFailed {
            pc: 0x0882,
            msg: "Assertion failed: 130 <= 128".to_string()
        }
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
    let ai_ops = preprocess_and_parse(op_src, &st).unwrap();
    assert!(Assembler::new().assemble(0x0800, &ai_ops).is_ok());

    // asm! macro
    let asm_res = crate::asm!(0x0800, ".assert 10 > 5\n rts").unwrap();
    assert_eq!(asm_res.data, vec![0x60]);
}

#[test]
fn test_width_hints_parsing_and_self_modifying() {
    let st = SymbolTable::new();

    // lda.w $0000 -> [0xad, 0x00, 0x00]
    let ai1 = preprocess_and_parse("lda.w $0000\n rts", &st).unwrap();
    let res1 = Assembler::new().assemble(0x0800, &ai1).unwrap();
    assert_eq!(res1.data, vec![0xad, 0x00, 0x00, 0x60]);

    // sta.w $00,x -> [0x9d, 0x00, 0x00]
    let ai2 = preprocess_and_parse("sta.w $00,x\n rts", &st).unwrap();
    let res2 = Assembler::new().assemble(0x0800, &ai2).unwrap();
    assert_eq!(res2.data, vec![0x9d, 0x00, 0x00, 0x60]);

    // lda.w $05,y -> [0xb9, 0x05, 0x00]
    let ai3 = preprocess_and_parse("lda.w $05,y\n rts", &st).unwrap();
    let res3 = Assembler::new().assemble(0x0800, &ai3).unwrap();
    assert_eq!(res3.data, vec![0xb9, 0x05, 0x00, 0x60]);

    // ldx.w $10,y -> [0xbe, 0x10, 0x00]
    let ai4 = preprocess_and_parse("ldx.w $10,y\n rts", &st).unwrap();
    let res4 = Assembler::new().assemble(0x0800, &ai4).unwrap();
    assert_eq!(res4.data, vec![0xbe, 0x10, 0x00, 0x60]);

    // Case-insensitivity: LDA.W $00
    let ai5 = preprocess_and_parse("LDA.W $00\n RTS", &st).unwrap();
    let res5 = Assembler::new().assemble(0x0800, &ai5).unwrap();
    assert_eq!(res5.data, vec![0xad, 0x00, 0x00, 0x60]);

    // ldx.z zp,y -> [0xb6, 0x02]
    let mut st_zp = SymbolTable::new();
    st_zp.set_label("zp", 0x02);
    let ai6 = preprocess_and_parse("ldx.z zp,y\n rts", &st_zp).unwrap();
    let res6 = Assembler::new()
        .with_values(&st_zp)
        .assemble(0x0800, &ai6)
        .unwrap();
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
    let ai = preprocess_and_parse(src, &st).unwrap();
    let res = Assembler::new().assemble(0x0800, &ai).unwrap();
    assert_eq!(res.data, vec![0xa5, 0x42, 0x60]);

    // Forward-referenced zero-page label landing >= $0100 returns ByteOutOfRange on final pass
    let src_err = concat!(
        "start:\n",
        "    lda.z fwd_zp\n",
        "    rts\n",
        "fwd_zp = $0200\n"
    );
    let ai_err = preprocess_and_parse(src_err, &st).unwrap();
    let res_err = Assembler::new().assemble(0x0800, &ai_err).unwrap_err();
    assert_eq!(
        res_err.kind,
        crate::LdastaErrorKind::ByteOutOfRange {
            pc: 0x0800,
            value: 0x0200,
        }
    );
}

#[test]
fn test_width_hints_invalid_combinations() {
    let st = SymbolTable::new();

    // inx.z -> InvalidAddressingMode (Implicit with .z)
    let ai1 = preprocess_and_parse("inx.z", &st).unwrap();
    assert_eq!(
        Assembler::new().assemble(0x0800, &ai1).unwrap_err().kind,
        crate::LdastaErrorKind::InvalidAddressingMode
    );

    // inx.w -> InvalidAddressingMode (Implicit with .w)
    let ai1w = preprocess_and_parse("inx.w", &st).unwrap();
    assert_eq!(
        Assembler::new().assemble(0x0800, &ai1w).unwrap_err().kind,
        crate::LdastaErrorKind::InvalidAddressingMode
    );

    // lda.w #$10 -> InvalidAddressingMode (Immediate with .w)
    let ai2 = preprocess_and_parse("lda.w #$10", &st).unwrap();
    assert_eq!(
        Assembler::new().assemble(0x0800, &ai2).unwrap_err().kind,
        crate::LdastaErrorKind::InvalidAddressingMode
    );

    // lda.z #$10 -> InvalidAddressingMode (Immediate with .z)
    let ai2z = preprocess_and_parse("lda.z #$10", &st).unwrap();
    assert_eq!(
        Assembler::new().assemble(0x0800, &ai2z).unwrap_err().kind,
        crate::LdastaErrorKind::InvalidAddressingMode
    );

    // bne.w target -> InvalidAddressingMode (Relative branch with .w)
    let ai3 = preprocess_and_parse("bne.w target\n target: rts", &st).unwrap();
    assert_eq!(
        Assembler::new().assemble(0x0800, &ai3).unwrap_err().kind,
        crate::LdastaErrorKind::InvalidAddressingMode
    );

    // bne.z target -> InvalidAddressingMode (Relative branch with .z)
    let ai3z = preprocess_and_parse("bne.z target\n target: rts", &st).unwrap();
    assert_eq!(
        Assembler::new().assemble(0x0800, &ai3z).unwrap_err().kind,
        crate::LdastaErrorKind::InvalidAddressingMode
    );

    // lda.z ($10),y -> InvalidAddressingMode (IndirectIndexed with .z)
    let ai4 = preprocess_and_parse("lda.z ($10),y", &st).unwrap();
    assert_eq!(
        Assembler::new().assemble(0x0800, &ai4).unwrap_err().kind,
        crate::LdastaErrorKind::InvalidAddressingMode
    );

    // jmp.z $0010 -> InvalidAddressingMode (JMP has no ZP mode)
    let ai5 = preprocess_and_parse("jmp.z $0010", &st).unwrap();
    assert_eq!(
        Assembler::new().assemble(0x0800, &ai5).unwrap_err().kind,
        crate::LdastaErrorKind::InvalidAddressingMode
    );

    // stx.w $10,y -> InvalidAddressingMode (STX has no ABY mode)
    let ai6 = preprocess_and_parse("stx.w $10,y", &st).unwrap();
    assert_eq!(
        Assembler::new().assemble(0x0800, &ai6).unwrap_err().kind,
        crate::LdastaErrorKind::InvalidAddressingMode
    );

    // sta.z $10,y -> InvalidAddressingMode (STA has no ZPY mode)
    let ai7 = preprocess_and_parse("sta.z $10,y", &st).unwrap();
    assert_eq!(
        Assembler::new().assemble(0x0800, &ai7).unwrap_err().kind,
        crate::LdastaErrorKind::InvalidAddressingMode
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
        let ai = preprocess_and_parse(src, &st).unwrap();
        let res = Assembler::new().assemble(0x0800, &ai).unwrap_err();
        assert_eq!(
            res.kind,
            crate::LdastaErrorKind::LabelNotFound(expected_sym.to_string()),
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
        .assemble(0x0800, &preprocess_and_parse(div_src, &st).unwrap())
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
        .assemble(0x0800, &preprocess_and_parse(align_src, &st).unwrap())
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
        .assemble(0x0800, &preprocess_and_parse(org_mid_src, &st).unwrap())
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
        .assemble(0x0800, &preprocess_and_parse(org_start_src, &st).unwrap())
        .unwrap();
    assert_eq!(org_start_res.addr, 0xc000);
    assert_eq!(org_start_res.data, vec![0xa9, 0x10, 0x60]);
    assert_eq!(org_start_res.symbols.get("entry"), Some(&0xc000));

    // .byt with forward difference must not fail with ByteOutOfRange on pass 0
    let byt_src = concat!("start:\n", ".byt end - start\n", "lda #$42\n", "end:\n");
    let byt_res = Assembler::new()
        .assemble(0x0800, &preprocess_and_parse(byt_src, &st).unwrap())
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
        .assemble(0x0800, &preprocess_and_parse(res_src, &st).unwrap())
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
        .assemble(0x0800, &preprocess_and_parse(chain_src, &st).unwrap())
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
        .assemble(0x0800, &preprocess_and_parse(branch_ok_src, &st).unwrap())
        .unwrap();
    assert_eq!(&branch_ok_res.data[0..4], &[0xf0, 127, 0xa5, 0x10]);

    // Truly out-of-range relative branch still errors with BranchOutOfRange
    let branch_err_src = concat!("beq target\n", ".res 128\n", "target:\n", "rts\n");
    let branch_err = Assembler::new()
        .assemble(0x0800, &preprocess_and_parse(branch_err_src, &st).unwrap())
        .unwrap_err();
    assert_eq!(
        branch_err.kind,
        crate::LdastaErrorKind::BranchOutOfRange {
            pc: 0x0801,
            delta: 128,
        }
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

    let items = preprocess_and_parse(src, &st).unwrap();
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
            0xad, 0x08, 0x08, 0xad, 0x07, 0x08, 0x60, 0x22, 0x11, 0xad, 0x0d, 0x08, 0x60, 0x33,
        ]
    );

    // Inner-only label is not visible in outer scope
    let leak_src = concat!(
        ".(\n",
        "inner_only:\n",
        "    nop\n",
        ".)\n",
        "    jmp inner_only\n"
    );
    let leak_err = Assembler::new()
        .assemble(0x0800, &preprocess_and_parse(leak_src, &st).unwrap())
        .unwrap_err();
    assert_eq!(
        leak_err.kind,
        crate::LdastaErrorKind::LabelNotFound("inner_only".to_string())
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

    let items = preprocess_and_parse(src, &st).unwrap();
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
            0xe8, 0x20, 0x0f, 0x08, 0xe8, 0xe8, 0x20, 0x00, 0x08, 0x20, 0x04, 0x08, 0x20, 0x05,
            0x08, 0x60, 0xa9, 0x03, 0xa9, 0x07,
        ]
    );
    assert_eq!(chunk.symbols.get("foo"), Some(&0x0800));
    assert_eq!(chunk.symbols.get("exported_fn"), Some(&0x080f));
    assert_eq!(chunk.symbols.get("root_const"), Some(&0x0007));

    // wop was defined into enclosing scope (s0), not root
    let wop_not_root_src = concat!(
        ".(\n",
        "    .(\n",
        "        @wop = 3\n",
        "    .)\n",
        ".)\n",
        "lda #wop\n"
    );
    let wop_err = Assembler::new()
        .assemble(0x0800, &preprocess_and_parse(wop_not_root_src, &st).unwrap())
        .unwrap_err();
    assert_eq!(
        wop_err.kind,
        crate::LdastaErrorKind::LabelNotFound("wop".to_string())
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
    let strict_err = Assembler::new()
        .assemble(
            0x0800,
            &preprocess_and_parse(strict_parent_src, &st).unwrap(),
        )
        .unwrap_err();
    assert_eq!(
        strict_err.kind,
        crate::LdastaErrorKind::LabelNotFound("@root_only".to_string())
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
        .assemble(0x0800, &preprocess_and_parse(ok_parent_src, &st).unwrap())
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
    let items = preprocess_and_parse(src, &st).unwrap();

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
        .assemble(0x0800, &preprocess_and_parse(zp_shadow_src, &st).unwrap())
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
        .assemble(0x0800, &preprocess_and_parse(abs_shadow_src, &st).unwrap())
        .unwrap();
    assert_eq!(
        abs_chunk.data,
        vec![0xad, 0x04, 0x08, 0x60, 0xe8, 0xa5, 0x10]
    );
}

#[test]
fn test_scope_errors_and_display() {
    let st = SymbolTable::new();

    // UnclosedScope
    let unclosed = Assembler::new()
        .assemble(0x0800, &preprocess_and_parse(".(\n nop", &st).unwrap())
        .unwrap_err();
    assert_eq!(unclosed.kind, crate::LdastaErrorKind::UnclosedScope);
    assert_eq!(
        crate::LdastaError::new(crate::LdastaErrorKind::UnclosedScope).to_string(),
        "Unclosed '.(' scope at end of input"
    );

    let nested_unclosed = Assembler::new()
        .assemble(
            0x0800,
            &preprocess_and_parse(".(\n .(\n nop\n .)", &st).unwrap(),
        )
        .unwrap_err();
    assert_eq!(nested_unclosed.kind, crate::LdastaErrorKind::UnclosedScope);

    // UnexpectedScopeClose
    let unexpected = Assembler::new()
        .assemble(0x0800, &preprocess_and_parse(".)", &st).unwrap())
        .unwrap_err();
    assert_eq!(unexpected.kind, crate::LdastaErrorKind::UnexpectedScopeClose);
    assert_eq!(
        crate::LdastaError::new(crate::LdastaErrorKind::UnexpectedScopeClose).to_string(),
        "Unexpected '.)' with no matching '.('"
    );

    let extra_close = Assembler::new()
        .assemble(
            0x0800,
            &preprocess_and_parse(".(\n nop\n .)\n .)", &st).unwrap(),
        )
        .unwrap_err();
    assert_eq!(
        extra_close.kind,
        crate::LdastaErrorKind::UnexpectedScopeClose
    );

    // ScopeUnderflow in expression, label, and assignment
    let underflow_expr = Assembler::new()
        .assemble(0x0800, &preprocess_and_parse("lda @foo", &st).unwrap())
        .unwrap_err();
    assert_eq!(
        underflow_expr.kind,
        crate::LdastaErrorKind::ScopeUnderflow {
            symbol: "@foo".to_string(),
            levels: 1,
            depth: 0,
        }
    );
    assert_eq!(
        crate::LdastaError::new(underflow_expr.kind.clone()).to_string(),
        "Symbol '@foo' traverses 1 parent scopes, but current scope depth is 0"
    );

    let underflow_nested = Assembler::new()
        .assemble(
            0x0800,
            &preprocess_and_parse(".(\n jsr @@foo\n .)", &st).unwrap(),
        )
        .unwrap_err();
    assert_eq!(
        underflow_nested.kind,
        crate::LdastaErrorKind::ScopeUnderflow {
            symbol: "@@foo".to_string(),
            levels: 2,
            depth: 1,
        }
    );

    let underflow_label = Assembler::new()
        .assemble(0x0800, &preprocess_and_parse("@bad:\n rts", &st).unwrap())
        .unwrap_err();
    assert_eq!(
        underflow_label.kind,
        crate::LdastaErrorKind::ScopeUnderflow {
            symbol: "@bad".to_string(),
            levels: 1,
            depth: 0,
        }
    );

    let underflow_assign = Assembler::new()
        .assemble(
            0x0800,
            &preprocess_and_parse(".(\n @@bad = 1\n .)", &st).unwrap(),
        )
        .unwrap_err();
    assert_eq!(
        underflow_assign.kind,
        crate::LdastaErrorKind::ScopeUnderflow {
            symbol: "@@bad".to_string(),
            levels: 2,
            depth: 1,
        }
    );

    // DuplicateLabel at root, within a scope, and via @ into parent scope
    let dup_root = Assembler::new()
        .assemble(
            0x0800,
            &preprocess_and_parse("dup:\n nop\n dup:\n rts", &st).unwrap(),
        )
        .unwrap_err();
    assert_eq!(
        dup_root.kind,
        crate::LdastaErrorKind::DuplicateLabel {
            name: "dup".to_string(),
        }
    );
    assert_eq!(
        crate::LdastaError::new(dup_root.kind.clone()).to_string(),
        "Duplicate label 'dup' in the same scope"
    );

    let dup_inner = Assembler::new()
        .assemble(
            0x0800,
            &preprocess_and_parse(".(\n dup:\n nop\n dup:\n rts\n .)", &st).unwrap(),
        )
        .unwrap_err();
    assert_eq!(
        dup_inner.kind,
        crate::LdastaErrorKind::DuplicateLabel {
            name: "dup".to_string(),
        }
    );

    let dup_via_at = Assembler::new()
        .assemble(
            0x0800,
            &preprocess_and_parse("dup:\n nop\n .(\n @dup:\n rts\n .)", &st).unwrap(),
        )
        .unwrap_err();
    assert_eq!(
        dup_via_at.kind,
        crate::LdastaErrorKind::DuplicateLabel {
            name: "dup".to_string(),
        }
    );

    // Constant reassignment in the same scope remains allowed
    let reassign = Assembler::new()
        .assemble(
            0x0800,
            &preprocess_and_parse("c = 1\n lda #c\n c = 2\n lda #c\n", &st).unwrap(),
        )
        .unwrap();
    assert_eq!(reassign.data, vec![0xa9, 0x01, 0xa9, 0x02]);
}

fn hexchars(src: &[u8]) -> String {
    src.iter()
        .map(|b| format!("{:02X} ", b))
        .collect::<String>()
}

#[test]
fn test_preprocessor_directives_and_errors() {
    use crate::LdastaErrorKind;
    use crate::assembler::preprocess_and_parse_with_origin;

    let mut st = SymbolTable::new();
    st.set_label("DEFINED_ZERO", 0);
    st.set_label("TRUTHY", 1);

    // #ifdef, #ifndef, #if, #else, #endif with ; comments on directive lines
    let src = concat!(
        "#ifdef DEFINED_ZERO ; defined even though 0\n",
        "    lda #$01\n",
        "#else ; should not be taken\n",
        "    lda #$02\n",
        "#endif ; end ifdef\n",
        "#ifndef MISSING\n",
        "    ldx #$03\n",
        "#endif\n",
        "#if DEFINED_ZERO\n",
        "    ldy #$04\n",
        "#else\n",
        "    ldy #$05\n",
        "#endif\n",
        "#if TRUTHY\n",
        "    inx\n",
        "#endif\n",
    );
    let nodes = preprocess_and_parse(src, &st).unwrap();
    let chunk = Assembler::new().assemble(0x0800, &nodes).unwrap();
    assert_eq!(
        chunk.data,
        vec![0xa9, 0x01, 0xa2, 0x03, 0xa0, 0x05, 0xe8]
    );

    // Nested #if inside inactive outer #if must stay inactive even across inner #else
    let nested_src = concat!(
        "#ifdef MISSING_OUTER\n",
        "    #ifdef DEFINED_ZERO\n",
        "        lda #$aa\n",
        "    #else\n",
        "        lda #$bb\n",
        "    #endif\n",
        "#else\n",
        "    lda #$cc\n",
        "#endif\n",
    );
    let nested_nodes = preprocess_and_parse(nested_src, &st).unwrap();
    let nested_chunk = Assembler::new().assemble(0x0800, &nested_nodes).unwrap();
    assert_eq!(nested_chunk.data, vec![0xa9, 0xcc]);

    // Line numbers preserved across skipped #if blocks
    let line_num_src = concat!(
        "#ifdef MISSING\n", // line 1
        "    lda #$01\n",   // line 2 (skipped)
        "    lda #$02\n",   // line 3 (skipped)
        "#endif\n",         // line 4
        "    lda missing_sym\n", // line 5
    );
    let nodes_ln = preprocess_and_parse_with_origin("test.asm", line_num_src, &st).unwrap();
    let err_ln = Assembler::new().assemble(0x0800, &nodes_ln).unwrap_err();
    assert_eq!(
        err_ln.kind,
        LdastaErrorKind::LabelNotFound("missing_sym".to_string())
    );
    let loc_ln = err_ln.loc.as_ref().unwrap();
    assert_eq!(loc_ln.origin.as_ref(), "test.asm");
    assert_eq!(loc_ln.line, 5);
    assert_eq!(loc_ln.snippet.trim(), "lda missing_sym");

    // Malformed preprocessor directives
    for bad in ["#if", "#ifdef", "#ifndef"] {
        let err = preprocess_and_parse(bad, &st).unwrap_err();
        assert!(
            matches!(err.kind, LdastaErrorKind::PreprocessorError { .. }),
            "expected PreprocessorError for {:?}, got {:?}",
            bad,
            err
        );
    }

    let dup_else = preprocess_and_parse("#ifdef TRUTHY\n nop\n#else\n nop\n#else\n#endif", &st)
        .unwrap_err();
    assert!(matches!(
        dup_else.kind,
        LdastaErrorKind::PreprocessorError { .. }
    ));
    assert_eq!(dup_else.loc.as_ref().unwrap().line, 5);

    let unmatched_else = preprocess_and_parse("#else\n#endif", &st).unwrap_err();
    assert!(matches!(
        unmatched_else.kind,
        LdastaErrorKind::PreprocessorError { .. }
    ));
    assert_eq!(unmatched_else.loc.as_ref().unwrap().line, 1);

    let unmatched_endif = preprocess_and_parse("nop\n#endif", &st).unwrap_err();
    assert!(matches!(
        unmatched_endif.kind,
        LdastaErrorKind::PreprocessorError { .. }
    ));
    assert_eq!(unmatched_endif.loc.as_ref().unwrap().line, 2);

    let unclosed_if = preprocess_and_parse("#ifdef TRUTHY\nnop", &st).unwrap_err();
    assert!(matches!(
        unclosed_if.kind,
        LdastaErrorKind::PreprocessorError { .. }
    ));
    assert_eq!(unclosed_if.loc.as_ref().unwrap().line, 1);

    let unknown_dir = preprocess_and_parse("#elif FOO", &st).unwrap_err();
    assert!(matches!(
        unknown_dir.kind,
        LdastaErrorKind::PreprocessorError { .. }
    ));

    // try_parse_asm! returns Err on preprocessor error
    assert!(crate::try_parse_asm!("#endif").is_err());
}

#[test]
fn test_strict_comment_and_line_parsing() {
    use crate::LdastaErrorKind;
    use crate::assembler::parser::parse_lines;

    let st = SymbolTable::new();

    // Standalone // comment rejected
    let err_standalone = preprocess_and_parse("lda #$01\n// c-style comment\nrts", &st).unwrap_err();
    assert!(matches!(
        err_standalone.kind,
        LdastaErrorKind::SyntaxError { .. }
    ));
    let loc1 = err_standalone.loc.as_ref().unwrap();
    assert_eq!(loc1.origin.as_ref(), "<input>");
    assert_eq!(loc1.line, 2);
    assert_eq!(loc1.snippet.as_ref(), "// c-style comment");

    // Trailing // comment rejected
    let err_trailing_slash = parse_lines(["lda #$01 // bad comment"]).unwrap_err();
    assert!(matches!(
        err_trailing_slash.kind,
        LdastaErrorKind::SyntaxError { .. }
    ));
    assert_eq!(err_trailing_slash.loc.as_ref().unwrap().line, 1);

    // Arbitrary trailing garbage rejected
    let err_garbage = parse_lines(["nop", "lda #$01 junk"]).unwrap_err();
    assert!(matches!(
        err_garbage.kind,
        LdastaErrorKind::SyntaxError { .. }
    ));
    let loc2 = err_garbage.loc.as_ref().unwrap();
    assert_eq!(loc2.line, 2);
    assert_eq!(loc2.snippet.as_ref(), "lda #$01 junk");
}

#[test]
fn test_asm_and_try_parse_asm_error_propagation() {
    use crate::LdastaErrorKind;

    let err_asm = crate::asm!(0x0800, "lda #$01 // invalid").unwrap_err();
    assert!(matches!(err_asm.kind, LdastaErrorKind::SyntaxError { .. }));
    assert!(err_asm.loc.as_ref().unwrap().origin.contains("mod.rs:"));

    let err_try = crate::try_parse_asm!("bogus_opcode_xyz").unwrap_err();
    assert!(matches!(err_try.kind, LdastaErrorKind::SyntaxError { .. }));
    assert!(err_try.loc.as_ref().unwrap().origin.contains("mod.rs:"));
}

#[test]
#[should_panic(expected = "parse_asm! syntax error at")]
fn test_parse_asm_panics_on_syntax_error() {
    let _ = crate::parse_asm!("lda #$01 // invalid");
}

#[test]
fn test_error_context_and_display() {
    use crate::{LayoutBuilder, LdastaErrorKind, SourceLoc};
    use std::sync::Arc;

    let loc = SourceLoc {
        origin: Arc::from("main.asm"),
        line: 42,
        snippet: Arc::from("    lda missing_lbl"),
    };
    let err = crate::LdastaError::new(LdastaErrorKind::LabelNotFound("missing_lbl".to_string()))
        .with_loc(loc)
        .with_section("code");
    assert_eq!(
        err.to_string(),
        "[section 'code'] main.asm:42: Symbol not found: missing_lbl | lda missing_lbl"
    );

    let caller_loc = SourceLoc {
        origin: Arc::from("src/demo.rs:36"),
        line: 2,
        snippet: Arc::from("lda missing_lbl"),
    };
    let caller_err =
        crate::LdastaError::new(LdastaErrorKind::LabelNotFound("missing_lbl".to_string()))
            .with_loc(caller_loc);
    assert_eq!(
        caller_err.to_string(),
        "src/demo.rs:36 (line 2): Symbol not found: missing_lbl | lda missing_lbl"
    );

    // TableNotFound in Assembler and LayoutBuilder
    let st = SymbolTable::new();
    let items = crate::assembler::preprocess_and_parse_with_origin(
        "tbl.asm",
        "nop\n.include_table missing_tbl",
        &st,
    )
    .unwrap();
    let tbl_err = LayoutBuilder::new()
        .section_asm("data", items)
        .load_fixed(0x2000)
        .build()
        .unwrap_err();
    assert_eq!(
        tbl_err.kind,
        LdastaErrorKind::TableNotFound {
            name: "missing_tbl".to_string(),
        }
    );
    assert_eq!(tbl_err.section.as_deref(), Some("data"));
    assert_eq!(tbl_err.loc.as_ref().unwrap().line, 2);
    assert_eq!(
        tbl_err.to_string(),
        "[section 'data'] tbl.asm:2: Data table not found: missing_tbl | .include_table missing_tbl"
    );
}

#[test]
fn test_expression_from_conversions() {
    use crate::Expression;

    // Integer conversions
    assert_eq!(Expression::from(0x42u8), Expression::literal(0x42));
    assert_eq!(Expression::from(0x1234u16), Expression::literal(0x1234));
    assert_eq!(Expression::from(0xabcdusize), Expression::literal(0xabcd));
    assert_eq!(Expression::from(-1i32), Expression::literal(0xffff));
    assert_eq!(Expression::from(-2i32), Expression::literal(0xfffe));
    assert_eq!(Expression::from(42i32), Expression::literal(42));

    // Smart identifier fast-path (trimmed)
    assert_eq!(Expression::from("*"), Expression::identifier("*"));
    assert_eq!(Expression::from("  *  "), Expression::identifier("*"));
    assert_eq!(Expression::from("label_1"), Expression::identifier("label_1"));
    assert_eq!(Expression::from(" @local "), Expression::identifier("@local"));
    assert_eq!(Expression::from("@@outer"), Expression::identifier("@@outer"));

    // String & &String
    let s = String::from("* + 8");
    assert_eq!(
        Expression::from(&s),
        Expression::sum(Expression::identifier("*"), Expression::literal(8))
    );
    assert_eq!(
        Expression::from(s),
        Expression::sum(Expression::identifier("*"), Expression::literal(8))
    );

    // Complex expression parsing
    assert_eq!(
        Expression::from("$0400 + 2"),
        Expression::sum(Expression::literal(0x0400), Expression::literal(2))
    );
    assert_eq!(
        Expression::from("<target"),
        Expression::lo_byte(Expression::identifier("target"))
    );
}

#[test]
#[should_panic(expected = "Invalid expression")]
fn test_expression_from_invalid_syntax_panics() {
    let _ = crate::Expression::from("$0400 +");
}

#[test]
#[should_panic(expected = "unexpected trailing characters")]
fn test_expression_from_trailing_garbage_panics() {
    let _ = crate::Expression::from("$0400 extra");
}

#[test]
fn test_code_builder_poke_doke_and_labels() {
    use crate::{CodeBuilder, LdastaErrorKind};

    let mut cb = CodeBuilder::new();
    cb.set_label("SCREEN", 0x0400);
    cb.poke(0xd020u16, 0x00u8);
    cb.poke(0x02u16, 0x42u8); // zero-page optimization
    cb.doke("SCREEN", "target");
    cb.asm("rts");
    cb.label("target");
    cb.asm("inx");

    let chunk = cb.assemble(0x080d).unwrap();
    // 0x080d: LDA #$00 (2), STA $D020 (3), LDA #$42 (2), STA $02 (2),
    //         LDA #<target (2), STA $0400 (3), LDA #>target (2), STA $0401 (3), RTS (1)
    // target = 0x080d + 20 = 0x0821
    assert_eq!(chunk.symbols.get("target"), Some(&0x0821));
    assert_eq!(
        chunk.data,
        vec![
            0xa9, 0x00, 0x8d, 0x20, 0xd0, // poke $d020, 0
            0xa9, 0x42, 0x85, 0x02,       // poke $02, $42 (zp)
            0xa9, 0x21, 0x8d, 0x00, 0x04, // doke SCREEN, target (lo)
            0xa9, 0x08, 0x8d, 0x01, 0x04, // doke SCREEN+1, target (hi)
            0x60,                         // rts
            0xe8,                         // target: inx
        ]
    );

    // poke with val > 0xff must fail (not auto-wrapped)
    let mut bad = CodeBuilder::new();
    let poke_line = line!() + 1;
    bad.poke(0x0400u16, 0x1234u16);
    let err = bad.assemble(0x080d).unwrap_err();
    assert_eq!(
        err.kind,
        LdastaErrorKind::ByteOutOfRange {
            pc: 0x080d,
            value: 0x1234,
        }
    );
    let loc = err.loc.as_ref().unwrap();
    assert!(loc.origin.ends_with("mod.rs"));
    assert_eq!(loc.line, poke_line);

    let imm_err = asm!(0x0800, "lda #$1234").unwrap_err();
    assert_eq!(
        imm_err.kind,
        LdastaErrorKind::ByteOutOfRange {
            pc: 0x0800,
            value: 0x1234,
        }
    );
}

#[test]
fn test_code_builder_assert_same_page_and_provenance() {
    use crate::{CodeBuilder, LdastaErrorKind};

    // Pass case with "* + 8"
    let mut ok = CodeBuilder::new();
    ok.assert_same_page("* + 8");
    ok.asm("nop\nnop");
    assert!(ok.assemble(0x0800).is_ok());

    // Fail case: crosses from page $08 to $09
    let mut fail = CodeBuilder::new();
    let assert_line = line!() + 1;
    fail.assert_same_page("* + 8");
    let err = fail.assemble(0x08fc).unwrap_err();
    assert!(matches!(err.kind, LdastaErrorKind::AssertionFailed { .. }));
    let loc = err.loc.as_ref().unwrap();
    assert!(loc.origin.ends_with("mod.rs"));
    assert_eq!(loc.line, assert_line);

    // Multi-line CodeBuilder::asm preserves inner line numbers and snippets
    let mut multi = CodeBuilder::new();
    let asm_line = line!() + 1;
    let parse_err = multi.try_asm("nop\nlda missing_sym\nrts");
    assert!(parse_err.is_ok());
    let asm_err = multi.assemble(0x080d).unwrap_err();
    assert_eq!(
        asm_err.kind,
        LdastaErrorKind::LabelNotFound("missing_sym".to_string())
    );
    let err_loc = asm_err.loc.as_ref().unwrap();
    assert!(err_loc.origin.ends_with(&format!("mod.rs:{}", asm_line)));
    assert_eq!(err_loc.line, 2);
    assert_eq!(err_loc.snippet.as_ref(), "lda missing_sym");
}

#[test]
fn test_prg_header_validation_and_io() {
    use crate::LdastaErrorKind;
    use crate::utils::{DataChunk, read_prg};

    assert_eq!(
        DataChunk::try_from_prg_contents(&[]).unwrap_err().kind,
        LdastaErrorKind::InvalidPrgHeader { len: 0 }
    );
    assert_eq!(
        DataChunk::try_from_prg_contents(&[0x01]).unwrap_err().kind,
        LdastaErrorKind::InvalidPrgHeader { len: 1 }
    );
    let valid = DataChunk::try_from_prg_contents(&[0x01, 0x08, 0x60]).unwrap();
    assert_eq!(valid.addr, 0x0801);
    assert_eq!(valid.data, vec![0x60]);

    let tmp_path = std::env::temp_dir().join("ldasta_short_test.prg");
    std::fs::write(&tmp_path, &[0x01]).unwrap();
    let io_err = read_prg(&tmp_path).unwrap_err();
    let _ = std::fs::remove_file(&tmp_path);
    assert_eq!(io_err.kind(), std::io::ErrorKind::UnexpectedEof);
    assert!(io_err.to_string().contains("PRG file shorter than 2-byte load address header"));
}
