use crate::assembler::{Assembler, preprocess_and_parse};
use crate::opcodes::GRID;
use crate::utils::DataChunk;
use crate::{Address, SymbolTable};
mod cpu;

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

pub trait BusLogger {
    fn log(&mut self, cycle: usize, address: Address, data: u8, write: bool);
}

pub struct CPU {
    pub mcpc: usize, // microcode program counter
    pub pc: u16,     // program counter
    pub db: u8,      // data bus
    pub ab: u16,     // address bus
    pub wa: bool,    // write assert
    pub a: u8,
    pub x: u8,
    pub y: u8,
    pub p: u8, // flags
    pub s: u8, // stack pointer

    latch: u8,
    ptr: u16,
    opcode: u8, // most recently fetched
    decode_mapping: Vec<usize>,
}

pub struct Emu {
    pub(crate) mem: Mem,
    pub(crate) cpu: CPU,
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
                    let registers = self.cpu.rstate();
                    let pc = self.cpu.ab as usize;
                    print!(" {:?}", GRID[self.mem.data[pc + 0] as usize].0);
                    print!(" {:02x}", self.mem.data[pc + 1]);
                    print!(" {:02x}", self.mem.data[pc + 2]);
                    print!("     {registers}")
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
    pub fn call<T>(&mut self, address: Address, limit: usize, l: &mut T) -> usize
    where
        T: BusLogger,
    {
        self.jmp(address);
        let start_sp = self.cpu.s;
        for t in 0..limit {
            self.step();
            l.log(t, self.cpu.ab as Address, self.cpu.db, self.cpu.wa);
            if self.cpu.mcpc == 0
                && self.mem.data[self.cpu.pc as usize] == 0x60
                && self.cpu.s == start_sp
            {
                return t + 1;
            }
        }
        limit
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

#[test]
fn test_emu() {
    let src = "lda#$48\n sec\n adc#$37\nrts\n";
    let st = SymbolTable::new();
    let sa: Address = 0x0800;

    let ai = preprocess_and_parse(src, &st);
    let assembled = Assembler::new().with_values(&st).assemble(sa, &ai);

    let mut e = Emu::new();
    e.set_verbose(true);
    e.load(&assembled);
    e.jmp(sa as u16);

    e.istep();
    e.istep();
    e.istep();
    e.istep();
}
