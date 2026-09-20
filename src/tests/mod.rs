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

use cpu_time::ProcessTime;

mod emu;
mod lorenz_harness;

fn time_imm(op: u8) {
    let mut e = Emu::new();
    e.cpu.p |= 8; // set decimal mode
    for ha in 0..0x8000 {
        let rv = ((ha * 123 + ha * ha * 37 + 129) >> 3) as u8;
        e.mem.data[ha * 2] = op;
        e.mem.data[ha * 2 + 1] = rv;
    }
    let start = ProcessTime::now();
    for _ in 0..100_000_000 {
        e.step();
    }
    println!("time_imm(0x{op:02x}) took {:?}", start.elapsed());
    println!("{}", e.cpu.rstate());
    println!();
}

fn hexchars(src: &[u8]) -> String {
    src.iter()
        .map(|b| format!("{:02X} ", b))
        .collect::<String>()
}
