use crate::assembler::{Assembler, preprocess_and_parse};
use crate::emu::{BusListener, Emu};
use crate::{Address, SymbolTable};

struct SidLog {
    trace: Vec<(usize, Address, u8)>,
}

impl SidLog {
    fn new() -> Self {
        Self { trace: Vec::new() }
    }
}

impl BusListener for SidLog {
    fn log(&mut self, cycle: usize, address: Address, data: u8, write: bool) {
        if address & 0xff00 == 0xd400 && write {
            self.trace.push((cycle, address & 0x1f, data))
        }
    }
}

#[test]
fn test_emu() -> Result<(), crate::LdastaError> {
    let src = "lda#$48\n sec\n jsr foo\n adc#$37\nrts\n foo:\n ldx#15\n stx $d418\n rts\n";
    let st = SymbolTable::new();
    let sa: Address = 0x0800;

    let ai = preprocess_and_parse(src, &st)?;
    let assembled = Assembler::new().with_values(&st).assemble(sa, &ai)?;

    let mut e = Emu::new();
    let mut l = SidLog::new();
    e.set_verbose(true);
    e.load(&assembled);
    let cc = e.call(sa, 40, &mut l);
    dbg!(l.trace);
    dbg!(cc);
    Ok(())
}
