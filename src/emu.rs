use crate::assembler::{Assembler, preprocess_and_parse};
use crate::opcodes::GRID;
use crate::opcodes::{AddressingMode, OpCat, Operation};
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
            let (operation, mode, opcat) = GRID[i].clone();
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
        let op = GRID[self.opcode as usize].0;
        let db = self.db;
        match op {
            Operation::ADC => 0,
            Operation::ALR => 0,
            Operation::ANC => 0,
            Operation::AND => 0,
            Operation::ARR => 0,
            Operation::ASL => 0,
            Operation::BCC => 0,
            Operation::BCS => 0,
            Operation::BEQ => 0,
            Operation::BIT => 0,
            Operation::BMI => 0,
            Operation::BNE => 0,
            Operation::BPL => 0,
            Operation::BRK => 0,
            Operation::BVC => 0,
            Operation::BVS => 0,
            Operation::CLC => 0,
            Operation::CLD => 0,
            Operation::CLI => 0,
            Operation::CLV => 0,
            Operation::CMP => 0,
            Operation::CPX => 0,
            Operation::CPY => 0,
            Operation::DCP => 0,
            Operation::DEC => 0,
            Operation::DEX => 0,
            Operation::DEY => 0,
            Operation::EOR => 0,
            Operation::INC => 0,
            Operation::INX => 0,
            Operation::INY => 0,
            Operation::ISC => 0,
            Operation::JMP => unreachable!(),
            Operation::JSR => unreachable!(),
            Operation::KIL => 0,
            Operation::LAS => 0,
            Operation::LAX => 0,
            Operation::LDA => {
                self.a = db;
                0
            }
            Operation::LDX => {
                self.a = db;
                0
            }
            Operation::LDY => {
                self.a = db;
                0
            }
            Operation::LSR => 0,
            Operation::NOP => 0,
            Operation::ORA => 0,
            Operation::PHA => 0,
            Operation::PHP => 0,
            Operation::PLA => 0,
            Operation::PLP => 0,
            Operation::RLA => 0,
            Operation::ROL => 0,
            Operation::ROR => 0,
            Operation::RRA => 0,
            Operation::RTI => unreachable!(),
            Operation::RTS => unreachable!(),
            Operation::SAX => 0,
            Operation::SBC => 0,
            Operation::SBX => 0,
            Operation::SEC => 0,
            Operation::SED => 0,
            Operation::SEI => 0,
            Operation::SHA => 0,
            Operation::SHX => 0,
            Operation::SHY => 0,
            Operation::SLO => 0,
            Operation::SRE => 0,
            Operation::STA => 0,
            Operation::STX => 0,
            Operation::STY => 0,
            Operation::TAS => 0,
            Operation::TAX => 0,
            Operation::TAY => 0,
            Operation::TSX => 0,
            Operation::TXA => 0,
            Operation::TXS => 0,
            Operation::TYA => 0,
            Operation::XAA => 0,
            Operation::UNKNOWN => unreachable!(),
        }
    }
    fn decode(&mut self) -> usize {
        self.opcode = self.db;
        // use opcode in self.db to look up next microcode pc
        self.decode_mapping[self.opcode as usize]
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

        let ompc = self.cpu.mcpc;
        self.cpu.step();
        println!("{}->{}", ompc, self.cpu.mcpc);
    }
}

include!(concat!(env!("OUT_DIR"), "/state_machine.rs"));

#[test]
fn test_emu() {
    let src = "lda#23\n   rts\n";
    let st = SymbolTable::new();
    let sa: Address = 0x0800;

    let ai = preprocess_and_parse(src, &st);
    let assembled = Assembler::new().with_values(&st).assemble(sa, &ai);

    let mut e = Emu::new();
    e.load(&assembled);
    e.jmp(sa as u16);

    e.step();
    e.step();
    println!("pc={:04x} A={:02x}", e.cpu.pc, e.cpu.a);
}
