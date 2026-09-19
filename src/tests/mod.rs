use crate::SymbolTable;
use crate::assembler::{Assembler, preprocess_and_parse};
use crate::emu::Emu;
use crate::utils::DataChunk;
use anyhow::{Context, Result};
use flate2::read::GzDecoder;
use petscii::PETSCII;
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use tar::Archive;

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

enum LorenzResult {
    Fail,
    Load(String),
    Timeout(usize),
}
#[test]
fn lorentz() -> Result<()> {
    let start = std::time::Instant::now();
    let mut test = "ldab".to_string(); // official start

    for i in 0..300 {
        let res = lorentz_test(&test, 40000000)?;
        match res {
            LorenzResult::Fail => panic!("lorenz test '{test}' failed after {i} passed"),
            LorenzResult::Timeout(t) => {
                println!("timeout after {} instructions", t);
                break;
            }
            LorenzResult::Load(name) => {
                if name == "trap1" {
                    println!("{} tests passed", i + 1);
                    break;
                }
                test = name;
            }
        }
    }
    let duration = start.elapsed();
    println!("lorenz test took {:?}", duration);
    Ok(())
}

#[test]
fn adctest() {
    {
        let res = lorentz_test(&"adcb", 40000000).unwrap();
        match res {
            LorenzResult::Fail => panic!("lorenz test 'adcb' failed "),
            LorenzResult::Timeout(t) => {
                println!("timeout after {} instructions", t);
            }
            LorenzResult::Load(_) => {}
        }
    }
    {
        time_imm(0x69); // adc#
        // time_imm(0xe9); // sbc#
        // time_imm(0x6b); // arr#
    }
}

use cpu_time::ProcessTime;

mod emu;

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

#[allow(dead_code)]
fn lorentz_test(test: &str, limit: usize) -> Result<LorenzResult> {
    // 1. Resolve the automated cache directory path smoothly
    let bin_path = ensure_lorenz_suite()?;

    let load = |test_name: &str| -> DataChunk {
        let file_path = bin_path.join(test_name);

        let path_str = file_path.to_string_lossy();
        crate::utils::read_prg(&path_str)
            .with_context(|| format!("Failed to read PRG file from path: {}", path_str))
            .unwrap()
    };

    let td = load(test);

    let irq = DataChunk::new(
        &[
            0x48, //PHA
            0x8A, //TXA
            0x48, //PHA
            0x98, //TYA
            0x48, //PHA
            0xBA, //TSX
            0xBD, 0x04, 0x01, //LDA    $0104,X
            0x29, 0x10, //AND    #$10
            0xF0, 0x03, //BEQ    $FF58
            0x6C, 0x16, 0x03, //JMP    ($0316)
            0x6C, 0x14, 0x03, //JMP    ($0314)
        ],
        0xff48,
    );

    let mut e = Emu::new();
    e.load(&td);
    e.load(&irq);

    e.poke(0x0002, 0x00);
    e.poke(0xA002, 0x00);
    e.poke(0xA003, 0x80);
    e.poke(0xFFFE, 0x48);
    e.poke(0xFFFF, 0xFF);
    e.poke(0x01FE, 0xFF);
    e.poke(0x01FF, 0x7F);

    e.poke(0xffd2, 0x60); // print
    e.poke(0xe16f, 0x60); // load
    e.poke(0xffe4, 0x60); // scan keyboard
    e.poke(0x8000, 0x60); // exit
    e.poke(0xa474, 0x60); // exit
    e.jmp(td.addr);
    let mut logstr = String::new();
    let mut print_time = 0;
    let mut last_char = 0;
    for i in 0..limit {
        let verbose = 3000 <= e.cycle_counter && e.cycle_counter < 1040;
        e.set_verbose(verbose);
        e.istep();

        if i % 5 == 7 && verbose {
            let cs = 0x0962;
            let cc = cs + 6;
            println!(
                "0x{cs:04x}:  {:?}(after)",
                hexchars(&e.mem.data[cs + 0..cs + 6])
            );
            println!(
                "0x{cc:04x}:  {:?}(right)",
                hexchars(&e.mem.data[cs + 6..cs + 12])
            );
        }
        match e.pc() {
            0xffd2 => {
                let c = e.acc();
                if c == 0x0d {
                    if print_time != 0 {
                        println!("{:80} t={print_time:8}..{last_char}", logstr);
                    }
                    logstr = String::new();
                } else if c == 0x91 { //cursor up
                } else {
                    if logstr.len() == 0 {
                        print_time = e.cycle_counter;
                    } else {
                        last_char = e.cycle_counter;
                    }
                    match PETSCII[c as usize] {
                        Some(s) => logstr = logstr + s.to_string().as_str(),
                        None => logstr = logstr + format!("[{:02x}]", c).as_str(),
                    }
                }
                // println!(
                //     "                                   icount = {:8} putc(${c:02x}) -> {logstr}",
                //     e.cycle_counter
                // );
            }
            0xe16f => {
                let flo = e.mem.data[0xbb] as u16; //      $BB is PETSCII filename address, low byte
                let fhi = e.mem.data[0xbc] as u16; //      $BC is PETSCII filename address, high byte
                let flen = e.mem.data[0xb7] as usize; //   $B7 is PETSCII filename length
                let addr = (flo | (fhi << 8)) as usize;
                let fnam = petscii::decode(&e.mem.data[addr..addr + flen], flen).to_lowercase();

                return Ok(LorenzResult::Load(fnam));
            } // load
            0xffe4 => {
                println!("key scan on cycle {}", e.cycle_counter);
                e.set_acc(3); // scan keyboard
                return Ok(LorenzResult::Fail);
            }
            0x8000 | 0xa474 => {
                println!("hit trap at {:04x} on cycle {}", e.pc(), e.cycle_counter);
                return Ok(LorenzResult::Fail);
            }
            _ => {}
        }
    }
    println!("{:80} t={print_time:8}..{last_char}", logstr);
    Ok(LorenzResult::Timeout(limit))
}

const LORENZ_URL: &str = "https://www.zimmers.net/anonftp/pub/cbm/crossplatform/emulators/msdos/pc64/testsuite-2.14.tar.gz";

fn ensure_lorenz_suite() -> Result<PathBuf> {
    // 1. Establish the clean, nested cache directory path
    let mut base_cache =
        dirs::cache_dir().context("Failed to detect standard OS cache directory")?;
    base_cache.push("ldasta");
    base_cache.push("lorenz"); // Added intermediate namespace tier

    let suite_dir = base_cache.join("Testsuite");

    // 2. Short-circuit: If the unpacked directory already exists, skip everything
    if suite_dir.exists() {
        return Ok(suite_dir); // Return the actual bin folder path directly
    }

    // 3. Ensure the nested base folder exists before streaming extraction
    fs::create_dir_all(&base_cache).context("Failed to initialize target workspace directories")?;

    println!("Lorenz test suite missing. Downloading archive...");

    // 4. Download the tarball over HTTP using a blocking client
    let response = reqwest::blocking::get(LORENZ_URL)
        .context("Network error while trying to fetch the Lorenz test archive")?;

    if !response.status().is_success() {
        anyhow::bail!("Server returned an error code: {}", response.status());
    }

    // 5. Stream decompression: HTTP Body -> Gzip Decoder -> Tar Unpacker
    let tar_stream = GzDecoder::new(response);
    let mut archive = Archive::new(tar_stream);

    println!("Unpacking archive directly into cache workspace...");
    archive
        .unpack(&base_cache) // Extracts inside ldasta/lorenz/ producing ldasta/lorenz/Testsuite
        .context("Extraction phase failed. The downloaded tarball archive might be corrupt.")?;

    Ok(suite_dir)
}
