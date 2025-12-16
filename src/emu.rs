use crate::assembler::{Assembler, preprocess_and_parse};
use crate::opcodes::GRID;
use crate::opcodes::{AddressingMode, OpCat, Operation};
use crate::utils::DataChunk;
use crate::{Address, SymbolTable};
use std::collections::HashMap;

const PSW_N: u8 = 0x80;
const PSW_V: u8 = 0x40;
const PSW_1: u8 = 0x20;
const PSW_B: u8 = 0x10;

const PSW_D: u8 = 0x08;
const PSW_I: u8 = 0x04;
const PSW_Z: u8 = 0x02;
const PSW_C: u8 = 0x01;

const ANE_MAGIC: u8 = 0xee;
const LAX_MAGIC: u8 = 0xee;

pub(crate) struct Mem {
    pub(crate) data: [u8; 65536],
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
fn qy(ptr: u16, x: u8, db: u8) -> u16 {
    let mut res = ptr.wrapping_add(x as u16);
    let m = m(db, 0xff);
    if (res & 0xff00) != (ptr & 0xff00) {
        res &= m;
    }
    res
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
            s: 0xf6,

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
    fn set_c(&mut self, c: u8) {
        self.p = (self.p & !PSW_C) | (c & PSW_C);
    }
    fn modify(&mut self, src: u8) -> u8 {
        let op = GRID[self.opcode as usize].0;
        match op {
            Operation::ASL => {
                self.set_c(src >> 7);
                self.set_nz(src << 1)
            }
            Operation::DCP => {
                let res = src.wrapping_sub(1);
                self.cmp(self.a, res);
                res
            }
            Operation::DEC => self.set_nz(src.wrapping_sub(1)),
            Operation::INC => self.set_nz(src.wrapping_add(1)),
            Operation::ISC => {
                let res = src.wrapping_add(1);
                self.sbc(res);
                res
            }
            Operation::LSR => {
                self.set_c(src & 1);
                self.set_nz(src >> 1)
            }
            Operation::RLA => {
                let oc = self.p & 1;
                self.set_c(src >> 7);
                let res = (src << 1) | oc;
                self.a = self.set_nz(self.a & res);
                res
            }
            Operation::ROL => {
                let oc = self.p & 1;
                self.set_c(src >> 7);
                self.set_nz((src << 1) | oc)
            }
            Operation::ROR => {
                let oc = (self.p & 1) << 7;
                self.set_c(src & 1);
                self.set_nz((src >> 1) | oc)
            }
            Operation::RRA => {
                let oc = (self.p & 1) << 7;
                self.set_c(src & 1);
                let res = (src >> 1) | oc;
                self.adc(res);
                res
            }
            Operation::SLO => {
                self.set_c(src >> 7);
                let res = src << 1;
                self.a = self.set_nz(self.a | res);
                res
            }
            Operation::SRE => {
                self.set_c(src & 1);
                let res = src >> 1;
                self.a = self.set_nz(self.a ^ res);
                res
            }
            _ => unreachable!(),
        }
    }
    fn wval(&mut self) -> u8 {
        let op = GRID[self.opcode as usize].0;
        match op {
            Operation::BCC => PSW_C & !self.p,
            Operation::BCS => PSW_C & self.p,
            Operation::BEQ => PSW_Z & self.p,
            Operation::BMI => PSW_N & self.p,
            Operation::BNE => PSW_Z & !self.p,
            Operation::BPL => PSW_N & !self.p,
            Operation::BVC => PSW_V & !self.p,
            Operation::BVS => PSW_V & self.p,
            Operation::PHA => self.a,
            Operation::PHP => self.p | PSW_B,
            Operation::SAX => self.a & self.x,
            Operation::SHA => self.x & self.a & ((self.ptr >> 8) as u8).wrapping_add(1),
            Operation::SHX => self.x & ((self.ptr >> 8) as u8).wrapping_add(1), // TODO, DMA fixup
            Operation::SHY => self.y & ((self.ptr >> 8) as u8).wrapping_add(1),
            Operation::STA => self.a,
            Operation::STX => self.x,
            Operation::STY => self.y,
            Operation::TAS => {
                // TODO, DMA fixup
                self.s = self.a & self.x;
                self.a & self.x & ((self.ptr >> 8) as u8).wrapping_add(1)
            }
            _ => unreachable!(),
        }
    }
    fn operation(&mut self) {
        let op = GRID[self.opcode as usize].0;
        let mode = GRID[self.opcode as usize].1;
        let mut operand = self.db;
        match op {
            Operation::ADC => self.adc(operand),
            Operation::ALR => {
                let res = self.a & operand;
                self.set_c(res & 1);
                self.a = self.set_nz(res >> 1);
            }
            Operation::ANC => {
                self.a = self.set_nz(self.a & operand);
                self.set_c(self.a >> 7);
            }
            Operation::AND => self.a = self.set_nz(self.a & operand),
            Operation::ARR => self.arr(operand),
            Operation::BIT => {
                self.p = self.p & !(PSW_V | PSW_N | PSW_Z);
                self.p |= operand & (PSW_N | PSW_V);
                if operand & self.a == 0 {
                    self.p |= PSW_Z;
                }
            }
            Operation::BRK => {}
            Operation::CLC => self.p &= !PSW_C,
            Operation::CLD => self.p &= !PSW_D,
            Operation::CLI => self.p &= !PSW_I,
            Operation::CLV => self.p &= !PSW_V,
            Operation::CMP => _ = self.cmp(self.a, operand),
            Operation::CPX => _ = self.cmp(self.x, operand),
            Operation::CPY => _ = self.cmp(self.y, operand),
            Operation::DEX => self.x = self.set_nz(self.x.wrapping_sub(1)),
            Operation::DEY => self.y = self.set_nz(self.y.wrapping_sub(1)),
            Operation::EOR => self.a = self.set_nz(self.a ^ operand),
            Operation::INX => self.x = self.set_nz(self.x.wrapping_add(1)),
            Operation::INY => self.y = self.set_nz(self.y.wrapping_add(1)),
            Operation::KIL => {}
            Operation::LAS => {
                self.a = self.set_nz(self.s & operand);
                self.x = self.a;
                self.s = self.a;
            }
            Operation::LAX => {
                if mode == AddressingMode::IMM {
                    operand &= self.a | LAX_MAGIC;
                }
                self.a = self.set_nz(operand);
                self.x = self.a;
            }
            Operation::LDA => self.a = self.set_nz(operand),
            Operation::LDX => self.x = self.set_nz(operand),
            Operation::LDY => self.y = self.set_nz(operand),
            Operation::NOP => (),
            Operation::ORA => self.a = self.set_nz(self.a | operand),
            Operation::PLA => self.a = self.set_nz(operand),
            Operation::PLP => self.p = operand | PSW_1,
            Operation::SBC => self.sbc(operand),
            Operation::SBX => self.x = self.cmp(self.a & self.x, operand),
            Operation::SEC => self.p |= PSW_C,
            Operation::SED => self.p |= PSW_D,
            Operation::SEI => self.p |= PSW_I,
            Operation::TAX => self.x = self.set_nz(self.a),
            Operation::TAY => self.y = self.set_nz(self.a),
            Operation::TSX => self.x = self.set_nz(self.s),
            Operation::TXA => self.a = self.set_nz(self.x),
            Operation::TXS => self.s = self.x,
            Operation::TYA => self.a = self.set_nz(self.y),
            Operation::XAA => self.a = self.set_nz((self.a | ANE_MAGIC) & self.x & operand),
            _ => unreachable!(),
        }
    }
    fn set_nz(&mut self, val: u8) -> u8 {
        self.p = (self.p & !(PSW_N | PSW_Z)) | (if val == 0 { PSW_Z } else { 0 }) | (val & PSW_N);
        val
    }
    fn adc(&mut self, value: u8) {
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
    }
    fn cmp(&mut self, reg: u8, value: u8) -> u8 {
        let tmp = (reg as u16).wrapping_sub(value as u16);
        if tmp < 0x100 {
            self.p |= PSW_C;
        } else {
            self.p &= !PSW_C;
        }
        self.set_nz(tmp as u8) // return result of subtraction for use by SBX
    }
    fn sbc(&mut self, value: u8) {
        let acc = self.a as u16;
        let src = value as u16;
        let borrow = (self.p & 1) as u16 ^ 1;

        let tmp = acc.wrapping_sub(src + borrow);
        self.p = (self.p & !(PSW_V | PSW_C)) | (((acc ^ tmp) & (acc ^ src) & 0x80) as u8 >> 1);
        if tmp < 0x100 {
            self.p |= PSW_C;
        }
        self.a = self.set_nz(tmp as u8);

        if (self.p & PSW_D) != 0 {
            let mut tmp_a = (acc & 0xf).wrapping_sub((src & 0xf) + borrow);
            if (tmp_a & 0x10) > 0 {
                tmp_a = ((tmp_a - 6) & 0xf) | ((acc & 0xf0).wrapping_sub((src & 0xf0) + 0x10));
            } else {
                tmp_a = (tmp_a & 0xf) | ((acc & 0xf0).wrapping_sub(src & 0xf0));
            }
            if (tmp_a & 0x100) == 0x100 {
                tmp_a -= 0x60;
            }
            self.a = tmp_a as u8
        }
    }
    fn arr(&mut self, mut oper: u8) {
        oper &= self.a;
        let mut res = self.set_nz((self.p << 7) | (oper >> 1));
        self.p &= !(PSW_V | PSW_C);
        self.p |= (res ^ oper) & PSW_V;

        if (self.p & PSW_D) != 0 {
            if (oper & 0xf) > 0x5 - (oper & 0x1) {
                res = (res & 0xf0) | (res.wrapping_add(0x6) & 0xf);
            }
            if (oper & 0xf0) > 0x50 - (oper & 0x10) {
                res = (res & 0x0f) | (res.wrapping_add(0x60) & 0xf0);
                self.p |= PSW_C;
            }
        } else {
            self.p |= (res >> 6) & 1;
        }
        self.a = res;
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
    pub(crate) mem: Mem,
    cpu: CPU,
    verbose: bool,
    pub(crate) cycle_counter: usize,
}
impl Emu {
    pub fn new() -> Emu {
        Emu {
            mem: Mem::new(),
            cpu: CPU::new(),
            verbose: false,
            cycle_counter: 0,
        }
    }
    pub fn load(&mut self, chunk: &DataChunk) {
        self.mem.load(chunk);
    }
    pub fn jmp(&mut self, address: u16) {
        self.cpu.jmp(address);
    }
    pub fn set_verbose(&mut self, verbose: bool) {
        self.verbose = verbose;
    }
    pub fn step(&mut self) {
        let ompc = self.cpu.mcpc;
        if self.cpu.wa {
            self.mem.data[self.cpu.ab as usize] = self.cpu.db;
            if self.verbose {
                println!(
                    "{:08}:   {:04x} <-  {:02x} ({:3})",
                    self.cycle_counter, self.cpu.ab, self.cpu.db, ompc
                );
            }
        } else {
            self.cpu.db = self.mem.data[self.cpu.ab as usize];
            if self.verbose {
                print!(
                    "{:08}:   {:04x}  -> {:02x} ({:3})",
                    self.cycle_counter, self.cpu.ab, self.cpu.db, ompc
                );
                if ompc == 0 {
                    print!(" {:?}", GRID[self.cpu.db as usize].0);
                    // print!(" {:02x}", self.mem.data[self.cpu.pc as usize]);
                    print!(" {:02x}", self.mem.data[self.cpu.pc as usize + 1]);
                    print!(" {:02x}", self.mem.data[self.cpu.pc as usize + 2]);
                    print!("      A:{:02x}", self.cpu.a);
                    print!(" X:{:02x}", self.cpu.x);
                    print!(" Y:{:02x}", self.cpu.y);
                    print!(" SP:{:02x}", self.cpu.s);
                    print!(" {}", vec![',', 'N'][(self.cpu.p as usize >> 7) & 1]);
                    print!(" {}", vec![',', 'V'][(self.cpu.p as usize >> 6) & 1]);
                    print!(" {}", vec![',', '-'][(self.cpu.p as usize >> 5) & 1]);
                    print!(" {}", vec![',', 'B'][(self.cpu.p as usize >> 4) & 1]);
                    print!(" {}", vec![',', 'D'][(self.cpu.p as usize >> 3) & 1]);
                    print!(" {}", vec![',', 'I'][(self.cpu.p as usize >> 2) & 1]);
                    print!(" {}", vec![',', 'Z'][(self.cpu.p as usize >> 1) & 1]);
                    print!(" {}", vec![',', 'C'][(self.cpu.p as usize >> 0) & 1]);
                }
                println!();
            }
        }

        self.cpu.step();
        self.cycle_counter += 1;
    }
    pub fn istep(&mut self) {
        loop {
            self.step();
            if self.cpu.mcpc == 0 {
                break;
            }
        }
    }
    pub fn pc(&self) -> u16 {
        self.cpu.pc
    }
    pub fn acc(&self) -> u8 {
        self.cpu.a
    }
    pub fn set_acc(&mut self, value: u8) {
        self.cpu.a = value;
    }

    pub fn poke(&mut self, address: u16, value: u8) {
        self.mem.data[address as usize] = value;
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
