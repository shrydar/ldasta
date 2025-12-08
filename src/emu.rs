use crate::assembler::{Assembler, preprocess_and_parse};
use crate::utils::DataChunk;
use crate::{Address, SymbolTable};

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

struct CPU {
    st: usize,
    pc: Address, // program counter
    db: u8,      // data bus
    ab: Address, //address bus
    wa: bool,    // write assert
}
impl CPU {
    fn new() -> CPU {
        CPU {
            st: 0,
            pc: 0,
            db: 0,
            ab: 0,
            wa: false,
        }
    }
    fn step(&mut self) {
        match self.st {
            0 => { // we just fetched an instruction.
                self.st = 1;
                self.wa = false
            }
            _ => panic!("unreachable"),
        }
    }
    fn jmp(&mut self, address: Address) {
        self.pc = address;
        self.st = 0;
        self.db = 0;
        self.ab = address;
        self.wa = false;
    }
}

struct Emu {
    mem: Mem,
    cpu: CPU,
}
impl Emu {
    fn new() -> Emu {
        Emu {
            mem: Mem::new(),
            cpu: CPU::new(),
        }
    }
    fn load(&mut self, chunk: &DataChunk) {
        self.mem.load(chunk);
    }
    fn jmp(&mut self, address: Address) {
        self.cpu.jmp(address);
    }
    fn step(&mut self) {
        if self.cpu.wa {
            self.mem.data[self.cpu.ab] = self.cpu.db;
        } else {
            self.cpu.db = self.mem.data[self.cpu.ab];
            println!("{:04x}: {:02x} (reading)", self.cpu.ab, self.cpu.db);
        }

        self.cpu.step();
    }
}

#[test]
fn test_emu() {
    let src = "lda#0\n   rts\n";
    let st = SymbolTable::new();
    let sa: Address = 0x0800;

    let ai = preprocess_and_parse(src, &st);
    let assembled = Assembler::new().with_values(&st).assemble(sa, &ai);

    let mut e = Emu::new();
    e.load(&assembled);
    e.jmp(sa);

    e.step();
}
