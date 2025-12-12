use crate::assembler::{Assembler, preprocess_and_parse};
use crate::opcodes::GRID;
use crate::opcodes::{AddressingMode, OpCat, Operation};
use crate::utils::DataChunk;
use crate::{Address, SymbolTable};
use std::collections::HashMap;

const PSW_N: u8 = 0x80;
const PSW_V: u8 = 0x40;
const PSW_1: u8 = 0x20;
const _PSW_B: u8 = 0x10;

const PSW_D: u8 = 0x08;
const PSW_I: u8 = 0x04;
const PSW_Z: u8 = 0x02;
const PSW_C: u8 = 0x01;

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
            p: PSW_1,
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
    fn modify(&mut self, src: u8) -> u8 {
        let op = GRID[self.opcode as usize].0;
        match op {
            Operation::ASL => src,
            Operation::DCP => src,
            Operation::DEC => self.set_nz(src.wrapping_sub(1)),
            Operation::INC => self.set_nz(src.wrapping_add(1)),
            Operation::ISC => src,
            Operation::LSR => src,
            Operation::RLA => src,
            Operation::ROL => src,
            Operation::ROR => src,
            Operation::RRA => src,
            Operation::SLO => src,
            Operation::SRE => src,
            _ => unreachable!(),
        }
    }
    fn operation(&mut self) -> u8 {
        let op = GRID[self.opcode as usize].0;
        let db = self.db;
        match op {
            Operation::ADC => self.adc(self.db),
            Operation::ALR => 0,
            Operation::ANC => 0,
            Operation::AND => {
                self.a &= self.db;
                self.set_nz(self.a)
            }
            Operation::ARR => 0,
            Operation::BCC => PSW_C & !self.p,
            Operation::BCS => PSW_C & self.p,
            Operation::BEQ => PSW_Z & self.p,
            Operation::BIT => 0,
            Operation::BMI => PSW_N & self.p,
            Operation::BNE => PSW_Z & !self.p,
            Operation::BPL => PSW_N & !self.p,
            Operation::BRK => 0,
            Operation::BVC => PSW_V & !self.p,
            Operation::BVS => PSW_V & self.p,
            Operation::CLC => {
                self.p &= !PSW_C;
                0
            }
            Operation::CLD => {
                self.p &= !PSW_D;
                0
            }
            Operation::CLI => {
                self.p &= !PSW_I;
                0
            }
            Operation::CLV => {
                self.p &= !PSW_V;
                0
            }
            Operation::CMP => 0,
            Operation::CPX => 0,
            Operation::CPY => 0,
            Operation::DEX => {
                self.x = self.set_nz(self.x.wrapping_sub(1));
                0
            }
            Operation::DEY => {
                self.y = self.set_nz(self.y.wrapping_sub(1));
                0
            }
            Operation::EOR => {
                self.a ^= self.db;
                self.set_nz(self.a)
            }
            Operation::INX => {
                self.x = self.set_nz(self.x.wrapping_add(1));
                0
            }
            Operation::INY => {
                self.y = self.set_nz(self.y.wrapping_add(1));
                0
            }
            Operation::KIL => 0,
            Operation::LAS => 0,
            Operation::LAX => 0,
            Operation::LDA => {
                self.a = db;
                self.set_nz(db)
            }
            Operation::LDX => {
                self.a = db;
                self.set_nz(db)
            }
            Operation::LDY => {
                self.a = db;
                self.set_nz(db)
            }
            Operation::NOP => 0,
            Operation::ORA => {
                self.a |= self.db;
                self.set_nz(self.a)
            }
            Operation::PHA => self.a,
            Operation::PHP => self.p,
            Operation::PLA => {
                self.a = db;
                0
            }
            Operation::PLP => {
                self.p = db | PSW_1;
                0
            }
            Operation::SAX => 0,
            Operation::SBC => 0,
            Operation::SBX => 0,
            Operation::SEC => {
                self.p |= PSW_C;
                0
            }
            Operation::SED => {
                self.p |= PSW_D;
                0
            }
            Operation::SEI => {
                self.p |= PSW_I;
                0
            }
            Operation::SHA => 0,
            Operation::SHX => 0,
            Operation::SHY => 0,
            Operation::STA => self.a,
            Operation::STX => self.x,
            Operation::STY => self.y,
            Operation::TAS => 0,
            Operation::TAX => {
                self.x = self.a;
                self.set_nz(self.a)
            }
            Operation::TAY => {
                self.y = self.a;
                self.set_nz(self.a)
            }
            Operation::TSX => {
                self.x = self.s;
                0
            }
            Operation::TXA => {
                self.a = self.x;
                self.set_nz(self.a)
            }
            Operation::TXS => {
                self.s = self.x;
                0
            }
            Operation::TYA => {
                self.a = self.y;
                self.set_nz(self.a)
            }
            Operation::XAA => 0,
            _ => unreachable!(),
        }
    }
    fn set_nz(&mut self, val: u8) -> u8 {
        self.p = (self.p & !(PSW_N | PSW_Z)) | (if val == 0 { PSW_Z } else { 0 }) | (val & PSW_N);
        val
    }
    fn adc(&mut self, value: u8) -> u8 {
        let oper = value as u16;
        let acc = self.a as u16;
        let carry = (self.p & 1) as u16;

        let mut tmp;
        if (self.p & PSW_D) != 0 {
            tmp = (acc & 0xf) + (oper & 0xf) + carry as u16;
            if tmp > 0x9 {
                tmp += 0x6;
            }
            if tmp <= 0x0f {
                tmp = (tmp & 0xf) + (acc & 0xf0) + (oper & 0xf0);
            } else {
                tmp = (tmp & 0xf) + (acc & 0xf0) + (oper & 0xf0) + 0x10;
            }
            if 0 == ((acc + oper + carry) & 0xff) {
                self.p |= PSW_Z
            } else {
                self.p &= !PSW_Z
            };
            self.p = (tmp as u8 & 0x80) | (self.p & 0x7f);
            self.det_overflow(oper, acc, tmp);
            if (tmp & 0x1f0) > 0x90 {
                tmp += 0x60;
            }
            if (tmp & 0xff0) > 0xf0 {
                self.p |= PSW_C
            } else {
                self.p &= !PSW_C
            }
        } else {
            tmp = oper + acc + carry;
            self.set_nz(tmp as u8);
            self.det_overflow(oper, acc, tmp);
            self.p &= !PSW_C;
            self.p |= (tmp >> 8) as u8;
        }
        self.a = tmp as u8;
        0
    }

    fn det_overflow(&mut self, oper: u16, acc: u16, tmp: u16) {
        if 0 == ((acc ^ oper) & 0x80) && 0 != ((acc ^ tmp) & 0x80) {
            self.p |= PSW_V
        } else {
            self.p &= !PSW_V
        };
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
    let src = "lda#$48\n sec\n adc#$37\nrts\n";
    let st = SymbolTable::new();
    let sa: Address = 0x0800;

    let ai = preprocess_and_parse(src, &st);
    let assembled = Assembler::new().with_values(&st).assemble(sa, &ai);

    let mut e = Emu::new();
    e.load(&assembled);
    e.jmp(sa as u16);

    e.step();
    e.step();
    println!("pc={:04x} A={:02x} P={:02x}", e.cpu.pc, e.cpu.a, e.cpu.p);
    e.step();
    e.step();
    println!("pc={:04x} A={:02x} P={:02x}", e.cpu.pc, e.cpu.a, e.cpu.p);
    e.step();
    e.step();
    println!("pc={:04x} A={:02x} P={:02x}", e.cpu.pc, e.cpu.a, e.cpu.p);
}
