use crate::SymbolTable;
use crate::assembler::{Assembler, preprocess_and_parse};
use crate::emu::Emu;
use crate::utils::DataChunk;
use petscii::PETSCII;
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

    let test = "staz"; // passes
    let td = load(test);
    println!("len = {}", td.len());
    println!("la = {}", td.addr);

    let mut e = Emu::new();
    e.load(&td);
    e.poke(0xffd2, 0x60); // print
    e.poke(0xe16f, 0x60); // load
    e.poke(0xffe4, 0x60); // scan keyboard
    e.poke(0x8000, 0x60); // exit
    e.poke(0xa474, 0x60); // exit
    e.jmp(td.addr as u16);
    let mut logstr = String::new();
    'timeloop: {
        for i in 0..4000000 {
            // e.set_verbose(39 < i && i < 100);
            e.istep();

            // if i % 10 == 0 {
            //     println!("0x08df:  {:?}", &e.mem.data[0x08df..0x08df + 6]);
            //     println!("0x08e5:  {:?}", &e.mem.data[0x08e5..0x08e5 + 6]);
            // }
            match e.pc() {
                0xffd2 => {
                    //print
                    let c = e.acc();
                    if c == 0x0d {
                        println!("{}", logstr);
                        logstr = String::new();
                    } else if c == 0x91 { //cursor up
                    } else {
                        match PETSCII[c as usize] {
                            Some(s) => logstr = logstr + s.to_string().as_str(),
                            None => logstr = logstr + format!("[{:02x}]", c).as_str(),
                        }
                    }
                    println!(
                        "                                   icount = {i:8} putc(${c:02x}) -> {logstr}"
                    );
                }
                0xe16f => {
                    println!("icount = {i}");
                    println!("load next..");
                    break 'timeloop;
                } // load
                0xffe4 => {
                    println!("icount = {i}");
                    println!("key scan ..");
                    e.set_acc(3); // scan keyboard
                    break 'timeloop;
                }
                0x8000 => break 'timeloop, // exit
                0xa474 => break 'timeloop, // exit
                _ => {}
            }
        }
        println!("{:}", logstr);
        println!("timeout");
    }
}
