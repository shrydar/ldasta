use crate::{Address, LdastaError, LdastaErrorKind, SymbolTable};
use std::fmt;
use std::fs::File;
use std::io;
use std::io::prelude::*;
use std::path::Path;

#[derive(Clone, Debug, PartialEq)]
pub struct DataChunk {
    pub data: Vec<u8>,
    pub addr: Address,
    pub symbols: SymbolTable,
}
impl DataChunk {
    pub fn new(data: &[u8], addr: Address) -> Self {
        DataChunk {
            data: data.to_vec(),
            addr,
            symbols: SymbolTable::new(),
        }
    }
    pub fn from_prg_contents(prg: &[u8]) -> Self {
        Self::try_from_prg_contents(prg).unwrap_or_else(|e| panic!("{}", e))
    }
    pub fn try_from_prg_contents(prg: &[u8]) -> Result<DataChunk, LdastaError> {
        if prg.len() < 2 {
            return Err(LdastaError::new(LdastaErrorKind::InvalidPrgHeader {
                len: prg.len(),
            }));
        }
        let data = prg[2..].to_vec();
        let lb = prg[0] as Address;
        let hb = prg[1] as Address;
        Ok(DataChunk {
            data,
            addr: lb + 256 * hb,
            symbols: SymbolTable::new(),
        })
    }
    pub fn end_addr(&self) -> Address {
        self.data.len() as Address + self.addr
    }
    pub fn len(&self) -> Address {
        self.data.len() as Address
    }

    pub fn concatenate(lhs: &DataChunk, rhs: &DataChunk) -> DataChunk {
        let ls = lhs.addr;
        let le = lhs.end_addr();
        let rs = rhs.addr;
        assert!(rs >= le);
        let mut cd: Vec<u8> = lhs.data.clone();
        if rs > le {
            cd.resize((rs - ls) as usize, 0);
        }
        cd.extend(&rhs.data[..]);
        DataChunk::new(&cd, lhs.addr)
    }
}

impl fmt::Display for DataChunk {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(
            f,
            "0x{:04x}-0x{:04x}: {:5} bytes",
            self.addr,
            self.end_addr(),
            self.data.len()
        )
    }
}
pub fn lo(addr: Address) -> u8 {
    (addr & 0xff) as u8
}
pub fn hi(addr: Address) -> u8 {
    ((addr >> 8) & 0xff) as u8
}

pub fn pack16(addr: Address) -> Vec<u8> {
    vec![lo(addr), hi(addr)]
}

pub fn read_prg(fnam: impl AsRef<Path>) -> Result<DataChunk, io::Error> {
    let v = std::fs::read(fnam)?;
    if v.len() < 2 {
        return Err(io::Error::new(
            io::ErrorKind::UnexpectedEof,
            "PRG file shorter than 2-byte load address header",
        ));
    }
    let chunk = DataChunk::from_prg_contents(&v);
    Ok(chunk)
}

pub fn write_prg(path: impl AsRef<Path>, chunk: &DataChunk) -> Result<(), io::Error> {
    let mut file = File::create(&path)?;
    let addrv = vec![(chunk.addr & 0xff) as u8, (chunk.addr >> 8) as u8];

    file.write_all(&addrv)?;
    file.write_all(&chunk.data)?;
    Ok(())
}
#[allow(dead_code)]
pub fn write_bin(fnam: &str, data: &Vec<u8>) -> Result<(), io::Error> {
    let path = Path::new(fnam);
    let mut file = File::create(&path)?;
    file.write_all(&data)?;
    Ok(())
}
