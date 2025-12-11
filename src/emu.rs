use crate::assembler::{Assembler, preprocess_and_parse};
use crate::opcodes::{AddressingMode, OpCat};
use crate::utils::DataChunk;
use crate::{Address, SymbolTable};
use std::collections::HashMap;

struct Mem {
    data: [u8; 65536],
}
impl Mem {
    fn new() -> Mem {
        Mem { data: [0; 65536] }
    }
    fn load(&mut self, chunk: &DataChunk) {
        for i in 0..chunk.len() {
            self.data[(chunk.addr + i) & 0xffff] = chunk.data[i];
        }
    }
}

fn gen_decode_mapping() -> Vec<usize> {
    let mut h = HashMap::new();
    for (mode, opcat, start) in MICROCODE_SEQUENCE_STARTS {
        h.insert((mode, opcat), start);
    }

    (0..256)
        .map(|i| {
            let (operation, mode, opcat) = crate::opcodes::GRID[i].clone();
            match h.get(&(mode.clone(), opcat.clone())) {
                Some(start) => *start,
                None => {
                    panic!("no mapping for opcode {i:02x} {i:3} ({operation:?}{mode:?}{opcat:?}")
                }
            }
        })
        .collect()
}

struct CPU {
    st: usize,
    pc: u16,  // program counter
    db: u8,   // data bus
    ab: u16,  //address bus
    wa: bool, // write assert
    a: u8,
    x: u8,
    y: u8,
    p: u8,
    s: u8,

    latch: u8,
    ptr: u16,
    mcpc: usize,
    opcode: u8, // most recently fetched
    decode_mapping: Vec<usize>,
}
fn qm(ptr: u16, x: u8) -> u16 {
    let x = x as u16;
    (ptr & 0xff00) | ((ptr + x) & 0x00ff)
}
fn m(hi: u8, lo: u8) -> u16 {
    ((hi as u16) << 8) | (lo as u16)
}
fn qs(ptr: u16, x: u8) -> u16 {
    ptr.wrapping_add(x as i8 as i16 as u16)
}
fn qu(ptr: u16, x: u8) -> u16 {
    ptr.wrapping_add(x as u16)
}
impl CPU {
    fn new() -> CPU {
        let decode_mapping = gen_decode_mapping();
        {
            let mut st = MICROCODE_SEQUENCE_STARTS
                .iter()
                .map(|x| x.2)
                .collect::<Vec<usize>>();
            st.push(STATE_MAX);
            println!("{st:?}");
            for hi in 0..16 {
                for lo in 0..16 {
                    let s = decode_mapping[hi * 16 + lo];
                    let q = st.binary_search(&s);
                    let l = match q {
                        Ok(q) => st[q + 1] - st[q] + 1,
                        Err(q) => s,
                    };
                    print!(" {l:3}");
                }
                println!();
            }
        }
        CPU {
            st: 0,
            pc: 0,
            db: 0, //data bus
            ab: 0, //address bus
            wa: false,
            a: 0,
            x: 0,
            y: 0,
            p: 0,
            s: 0,

            latch: 0,
            ptr: 0,
            mcpc: 0,
            opcode: 0,
            decode_mapping,
        }
    }
    fn jmp(&mut self, address: u16) {
        self.pc = address;
        self.st = 0;
        self.db = 0;
        self.ab = address;
        self.wa = false;
    }
    fn operation(&mut self) -> u8 {
        0
    }
    fn decode(&mut self) -> usize {
        self.opcode = self.db;
        // use opcode in self.db to look up next microcode pc
        0
    }
}
include!(concat!(env!("OUT_DIR"), "/state_machine_steps.rs"));

pub struct Emu {
    mem: Mem,
    cpu: CPU,
}
impl Emu {
    pub fn new() -> Emu {
        Emu {
            mem: Mem::new(),
            cpu: CPU::new(),
        }
    }
    pub fn load(&mut self, chunk: &DataChunk) {
        self.mem.load(chunk);
    }
    pub fn jmp(&mut self, address: u16) {
        self.cpu.jmp(address);
    }
    pub fn step(&mut self) {
        if self.cpu.wa {
            self.mem.data[self.cpu.ab as usize] = self.cpu.db;
        } else {
            self.cpu.db = self.mem.data[self.cpu.ab as usize];
            println!("{:04x}: {:02x} (reading)", self.cpu.ab, self.cpu.db);
        }

        self.cpu.step();
    }
}

include!(concat!(env!("OUT_DIR"), "/state_machine.rs"));

#[test]
fn test_emu() {
    let src = "lda#0\n   rts\n";
    let st = SymbolTable::new();
    let sa: Address = 0x0800;

    let ai = preprocess_and_parse(src, &st);
    let assembled = Assembler::new().with_values(&st).assemble(sa, &ai);

    let mut e = Emu::new();
    e.load(&assembled);
    e.jmp(sa as u16);

    e.step();
}
