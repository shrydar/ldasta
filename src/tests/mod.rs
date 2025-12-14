use crate::SymbolTable;
use crate::assembler::{Assembler, preprocess_and_parse};
use crate::emu::Emu;
use crate::utils::DataChunk;
use std::collections::HashMap;

#[test]
fn asmtest() {
    let src = concat!("start:\n", "   lda#q\n", "   rts\n");
    let mut st = SymbolTable::new();
    st.set_label("q", 23);

    let ai = preprocess_and_parse(src, &st);

    let assembled = Assembler::new().with_values(&st).assemble(0x080d, &ai);

    assert_eq!(
        assembled,
        DataChunk {
            data: vec![169u8, 23, 96,],
            addr: 2061,
            symbols: SymbolTable {
                labels: HashMap::from([(String::from("start"), 2061), (String::from("q"), 23),]),
            },
        }
    )
}

#[test]
fn smol() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/examples/simple.asm");
    let src = std::fs::read_to_string(path).unwrap();
    let st = SymbolTable::new();
    let ai = preprocess_and_parse(&src, &st);
    let assembled = Assembler::new().with_values(&st).assemble(0x0800, &ai);
    println!("{:?}", assembled);
    println!("{:?}", assembled.symbols);
    assert_eq!(assembled.len(), 3);
    assert_eq!(assembled.data, vec![169, 23, 96]);
    assert_eq!(assembled.symbols.get("start"), Some(&0x0800));
}

#[test]
fn lorentz() {
    let path = "/Users/shrydar/c64/tests/lorenz/testsuite-2.15/bin";
    let load = |test_name: &str| -> DataChunk {
        let nam = format!("{path}/{}", test_name);
        crate::utils::read_prg(&nam).unwrap()
    };

    let test = "staz";
    let td = load(test);
    println!("len = {}", td.len());
    println!("la = {}", td.addr);

    let mut e = Emu::new();
    e.load(&td);
    e.jmp(td.addr as u16);
    for _ in 0..40 {
        e.step();
    }
}
