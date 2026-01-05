use std::collections::HashMap;

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum AddressingMode {
    IMP, //
    IMM, // #$00
    AZP, // $00
    ZPX, // $00,X
    ZPY, // $00,Y
    IZX, // ($00,X)
    IZY, // ($00),Y
    ABS, // $0000
    ABX, // $0000,X
    ABY, // $0000,Y
    IND, // ($0000)
    REL, // $0000 (PC-relative)
    INVALID,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum OpCat {
    Read,
    RMW,
    Write,
    Yellow, // like write, but does the address fuckery for the yellow group of unintendeds
    Break,
    RTI,
    Push,
    Pop,
    Misc,
    Branch,
    Call,
    Return,
}

#[allow(dead_code)]
pub fn opcode_to_operand_count(o: usize) -> usize {
    mode_to_operand_count(&GRID[o].1)
}

#[allow(dead_code)]
pub fn mode_to_operand_count(m: &AddressingMode) -> usize {
    match m {
        AddressingMode::IMP => 0,
        AddressingMode::IMM => 1,
        AddressingMode::AZP => 1,
        AddressingMode::ZPX => 1,
        AddressingMode::ZPY => 1,
        AddressingMode::IZX => 1,
        AddressingMode::IZY => 1,
        AddressingMode::ABS => 2,
        AddressingMode::ABX => 2,
        AddressingMode::ABY => 2,
        AddressingMode::IND => 2,
        AddressingMode::REL => 2,
        AddressingMode::INVALID => unreachable!(),
    }
}

#[derive(Debug, PartialEq, Eq, Hash, Clone, Copy)]
pub enum Operation {
    ADC,
    ALR,
    ANC,
    AND,
    ARR,
    ASL,
    BCC,
    BCS,
    BEQ,
    BIT,
    BMI,
    BNE,
    BPL,
    BRK,
    BVC,
    BVS,
    CLC,
    CLD,
    CLI,
    CLV,
    CMP,
    CPX,
    CPY,
    DCP,
    DEC,
    DEX,
    DEY,
    EOR,
    INC,
    INX,
    INY,
    ISC,
    JMP,
    JSR,
    KIL,
    LAS,
    LAX,
    LDA,
    LDX,
    LDY,
    LSR,
    NOP,
    ORA,
    PHA,
    PHP,
    PLA,
    PLP,
    RLA,
    ROL,
    ROR,
    RRA,
    RTI,
    RTS,
    SAX,
    SBC,
    SBX,
    SEC,
    SED,
    SEI,
    SHA,
    SHX,
    SHY,
    SLO,
    SRE,
    STA,
    STX,
    STY,
    TAS,
    TAX,
    TAY,
    TSX,
    TXA,
    TXS,
    TYA,
    XAA,
    UNKNOWN,
}

impl From<&str> for Operation {
    fn from(i: &str) -> Self {
        match i.to_lowercase().as_str() {
            "adc" => Operation::ADC,
            "alr" => Operation::ALR,
            "anc" => Operation::ANC,
            "and" => Operation::AND,
            "arr" => Operation::ARR,
            "asl" => Operation::ASL,
            "bcc" => Operation::BCC,
            "bcs" => Operation::BCS,
            "beq" => Operation::BEQ,
            "bit" => Operation::BIT,
            "bmi" => Operation::BMI,
            "bne" => Operation::BNE,
            "bpl" => Operation::BPL,
            "brk" => Operation::BRK,
            "bvc" => Operation::BVC,
            "bvs" => Operation::BVS,
            "clc" => Operation::CLC,
            "cld" => Operation::CLD,
            "cli" => Operation::CLI,
            "clv" => Operation::CLV,
            "cmp" => Operation::CMP,
            "cpx" => Operation::CPX,
            "cpy" => Operation::CPY,
            "dcp" => Operation::DCP,
            "dec" => Operation::DEC,
            "dex" => Operation::DEX,
            "dey" => Operation::DEY,
            "eor" => Operation::EOR,
            "inc" => Operation::INC,
            "inx" => Operation::INX,
            "iny" => Operation::INY,
            "isc" => Operation::ISC,
            "jmp" => Operation::JMP,
            "jsr" => Operation::JSR,
            "kil" => Operation::KIL,
            "las" => Operation::LAS,
            "lax" => Operation::LAX,
            "lda" => Operation::LDA,
            "ldx" => Operation::LDX,
            "ldy" => Operation::LDY,
            "lsr" => Operation::LSR,
            "nop" => Operation::NOP,
            "ora" => Operation::ORA,
            "pha" => Operation::PHA,
            "php" => Operation::PHP,
            "pla" => Operation::PLA,
            "plp" => Operation::PLP,
            "rla" => Operation::RLA,
            "rol" => Operation::ROL,
            "ror" => Operation::ROR,
            "rra" => Operation::RRA,
            "rti" => Operation::RTI,
            "rts" => Operation::RTS,
            "sax" => Operation::SAX,
            "sbc" => Operation::SBC,
            "sbx" => Operation::SBX,
            "sec" => Operation::SEC,
            "sed" => Operation::SED,
            "sei" => Operation::SEI,
            "sha" => Operation::SHA,
            "shx" => Operation::SHX,
            "shy" => Operation::SHY,
            "slo" => Operation::SLO,
            "sre" => Operation::SRE,
            "sta" => Operation::STA,
            "stx" => Operation::STX,
            "sty" => Operation::STY,
            "tas" => Operation::TAS,
            "tax" => Operation::TAX,
            "tay" => Operation::TAY,
            "tsx" => Operation::TSX,
            "txa" => Operation::TXA,
            "txs" => Operation::TXS,
            "tya" => Operation::TYA,
            "xaa" => Operation::XAA,
            _ => Operation::UNKNOWN,
        }
    }
}
pub(crate) const GRID: [(Operation, AddressingMode, OpCat); 256] = [
    (Operation::BRK, AddressingMode::IMP, OpCat::Break), //  0x00  BRK impl
    (Operation::ORA, AddressingMode::IZX, OpCat::Read),  //  0x01  ORA X,ind
    (Operation::KIL, AddressingMode::IMP, OpCat::Misc),  //  0x02  JAM
    (Operation::SLO, AddressingMode::IZX, OpCat::RMW),   //  0x03  SLO X,ind
    (Operation::NOP, AddressingMode::AZP, OpCat::Read),  //  0x04  NOP zpg
    (Operation::ORA, AddressingMode::AZP, OpCat::Read),  //  0x05  ORA zpg
    (Operation::ASL, AddressingMode::AZP, OpCat::RMW),   //  0x06  ASL zpg
    (Operation::SLO, AddressingMode::AZP, OpCat::RMW),   //  0x07  SLO zpg
    (Operation::PHP, AddressingMode::IMP, OpCat::Push),  //  0x08  PHP impl
    (Operation::ORA, AddressingMode::IMM, OpCat::Read),  //  0x09  ORA #
    (Operation::ASL, AddressingMode::IMP, OpCat::RMW),   //  0x0a  ASL A
    (Operation::ANC, AddressingMode::IMM, OpCat::Read),  //  0x0b  ANC #
    (Operation::NOP, AddressingMode::ABS, OpCat::Read),  //  0x0c  NOP abs
    (Operation::ORA, AddressingMode::ABS, OpCat::Read),  //  0x0d  ORA abs
    (Operation::ASL, AddressingMode::ABS, OpCat::RMW),   //  0x0e  ASL abs
    (Operation::SLO, AddressingMode::ABS, OpCat::RMW),   //  0x0f  SLO abs
    (Operation::BPL, AddressingMode::REL, OpCat::Branch), // 0x10  BPL rel
    (Operation::ORA, AddressingMode::IZY, OpCat::Read),  //  0x11  ORA ind,Y
    (Operation::KIL, AddressingMode::IMP, OpCat::Misc),  //  0x12  JAM
    (Operation::SLO, AddressingMode::IZY, OpCat::RMW),   //  0x13  SLO ind,Y
    (Operation::NOP, AddressingMode::ZPX, OpCat::Read),  //  0x14  NOP zpg,X
    (Operation::ORA, AddressingMode::ZPX, OpCat::Read),  //  0x15  ORA zpg,X
    (Operation::ASL, AddressingMode::ZPX, OpCat::RMW),   //  0x16  ASL zpg,X
    (Operation::SLO, AddressingMode::ZPX, OpCat::RMW),   //  0x17  SLO zpg,X
    (Operation::CLC, AddressingMode::IMP, OpCat::Misc),  //  0x18  CLC impl
    (Operation::ORA, AddressingMode::ABY, OpCat::Read),  //  0x19  ORA abs,Y
    (Operation::NOP, AddressingMode::IMP, OpCat::Misc),  //  0x1a  NOP impl
    (Operation::SLO, AddressingMode::ABY, OpCat::RMW),   //  0x1b  SLO abs,Y
    (Operation::NOP, AddressingMode::ABX, OpCat::Read),  //  0x1c  NOP abs,X
    (Operation::ORA, AddressingMode::ABX, OpCat::Read),  //  0x1d  ORA abs,X
    (Operation::ASL, AddressingMode::ABX, OpCat::RMW),   //  0x1e  ASL abs,X
    (Operation::SLO, AddressingMode::ABX, OpCat::RMW),   //  0x1f  SLO abs,X
    (Operation::JSR, AddressingMode::ABS, OpCat::Call),  //  0x20  JSR abs
    (Operation::AND, AddressingMode::IZX, OpCat::Read),  //  0x21  AND X,ind
    (Operation::KIL, AddressingMode::IMP, OpCat::Misc),  //  0x22  JAM
    (Operation::RLA, AddressingMode::IZX, OpCat::RMW),   //  0x23  RLA X,ind
    (Operation::BIT, AddressingMode::AZP, OpCat::Read),  //  0x24  BIT zpg
    (Operation::AND, AddressingMode::AZP, OpCat::Read),  //  0x25  AND zpg
    (Operation::ROL, AddressingMode::AZP, OpCat::RMW),   //  0x26  ROL zpg
    (Operation::RLA, AddressingMode::AZP, OpCat::RMW),   //  0x27  RLA zpg
    (Operation::PLP, AddressingMode::IMP, OpCat::Pop),   //  0x28  PLP impl
    (Operation::AND, AddressingMode::IMM, OpCat::Read),  //  0x29  AND #
    (Operation::ROL, AddressingMode::IMP, OpCat::RMW),   //  0x2a  ROL A
    (Operation::ANC, AddressingMode::IMM, OpCat::Read),  //  0x2b  ANC #
    (Operation::BIT, AddressingMode::ABS, OpCat::Read),  //  0x2c  BIT abs
    (Operation::AND, AddressingMode::ABS, OpCat::Read),  //  0x2d  AND abs
    (Operation::ROL, AddressingMode::ABS, OpCat::RMW),   //  0x2e  ROL abs
    (Operation::RLA, AddressingMode::ABS, OpCat::RMW),   //  0x2f  RLA abs
    (Operation::BMI, AddressingMode::REL, OpCat::Branch), // 0x30  BMI rel
    (Operation::AND, AddressingMode::IZY, OpCat::Read),  //  0x31  AND ind,Y
    (Operation::KIL, AddressingMode::IMP, OpCat::Misc),  //  0x32  JAM
    (Operation::RLA, AddressingMode::IZY, OpCat::RMW),   //  0x33  RLA ind,Y
    (Operation::NOP, AddressingMode::ZPX, OpCat::Read),  //  0x34  NOP zpg,X
    (Operation::AND, AddressingMode::ZPX, OpCat::Read),  //  0x35  AND zpg,X
    (Operation::ROL, AddressingMode::ZPX, OpCat::RMW),   //  0x36  ROL zpg,X
    (Operation::RLA, AddressingMode::ZPX, OpCat::RMW),   //  0x37  RLA zpg,X
    (Operation::SEC, AddressingMode::IMP, OpCat::Misc),  //  0x38  SEC impl
    (Operation::AND, AddressingMode::ABY, OpCat::Read),  //  0x39  AND abs,Y
    (Operation::NOP, AddressingMode::IMP, OpCat::Misc),  //  0x3a  NOP impl
    (Operation::RLA, AddressingMode::ABY, OpCat::RMW),   //  0x3b  RLA abs,Y
    (Operation::NOP, AddressingMode::ABX, OpCat::Read),  //  0x3c  NOP abs,X
    (Operation::AND, AddressingMode::ABX, OpCat::Read),  //  0x3d  AND abs,X
    (Operation::ROL, AddressingMode::ABX, OpCat::RMW),   //  0x3e  ROL abs,X
    (Operation::RLA, AddressingMode::ABX, OpCat::RMW),   //  0x3f  RLA abs,X
    (Operation::RTI, AddressingMode::IMP, OpCat::RTI),   //  0x40  RTI impl
    (Operation::EOR, AddressingMode::IZX, OpCat::Read),  //  0x41  EOR X,ind
    (Operation::KIL, AddressingMode::IMP, OpCat::Misc),  //  0x42  JAM
    (Operation::SRE, AddressingMode::IZX, OpCat::RMW),   //  0x43  SRE X,ind
    (Operation::NOP, AddressingMode::AZP, OpCat::Read),  //  0x44  NOP zpg
    (Operation::EOR, AddressingMode::AZP, OpCat::Read),  //  0x45  EOR zpg
    (Operation::LSR, AddressingMode::AZP, OpCat::RMW),   //  0x46  LSR zpg
    (Operation::SRE, AddressingMode::AZP, OpCat::RMW),   //  0x47  SRE zpg
    (Operation::PHA, AddressingMode::IMP, OpCat::Push),  //  0x48  PHA impl
    (Operation::EOR, AddressingMode::IMM, OpCat::Read),  //  0x49  EOR #
    (Operation::LSR, AddressingMode::IMP, OpCat::RMW),   //  0x4a  LSR A
    (Operation::ALR, AddressingMode::IMM, OpCat::Read),  //  0x4b  ALR #
    (Operation::JMP, AddressingMode::ABS, OpCat::Branch), // 0x4c  JMP abs
    (Operation::EOR, AddressingMode::ABS, OpCat::Read),  //  0x4d  EOR abs
    (Operation::LSR, AddressingMode::ABS, OpCat::RMW),   //  0x4e  LSR abs
    (Operation::SRE, AddressingMode::ABS, OpCat::RMW),   //  0x4f  SRE abs
    (Operation::BVC, AddressingMode::REL, OpCat::Branch), // 0x50  BVC rel
    (Operation::EOR, AddressingMode::IZY, OpCat::Read),  //  0x51  EOR ind,Y
    (Operation::KIL, AddressingMode::IMP, OpCat::Misc),  //  0x52  JAM
    (Operation::SRE, AddressingMode::IZY, OpCat::RMW),   //  0x53  SRE ind,Y
    (Operation::NOP, AddressingMode::ZPX, OpCat::Read),  //  0x54  NOP zpg,X
    (Operation::EOR, AddressingMode::ZPX, OpCat::Read),  //  0x55  EOR zpg,X
    (Operation::LSR, AddressingMode::ZPX, OpCat::RMW),   //  0x56  LSR zpg,X
    (Operation::SRE, AddressingMode::ZPX, OpCat::RMW),   //  0x57  SRE zpg,X
    (Operation::CLI, AddressingMode::IMP, OpCat::Misc),  //  0x58  CLI impl
    (Operation::EOR, AddressingMode::ABY, OpCat::Read),  //  0x59  EOR abs,Y
    (Operation::NOP, AddressingMode::IMP, OpCat::Misc),  //  0x5a  NOP impl
    (Operation::SRE, AddressingMode::ABY, OpCat::RMW),   //  0x5b  SRE abs,Y
    (Operation::NOP, AddressingMode::ABX, OpCat::Read),  //  0x5c  NOP abs,X
    (Operation::EOR, AddressingMode::ABX, OpCat::Read),  //  0x5d  EOR abs,X
    (Operation::LSR, AddressingMode::ABX, OpCat::RMW),   //  0x5e  LSR abs,X
    (Operation::SRE, AddressingMode::ABX, OpCat::RMW),   //  0x5f  SRE abs,X
    (Operation::RTS, AddressingMode::IMP, OpCat::Return), // 0x60  RTS impl
    (Operation::ADC, AddressingMode::IZX, OpCat::Read),  //  0x61  ADC X,ind
    (Operation::KIL, AddressingMode::IMP, OpCat::Misc),  //  0x62  JAM
    (Operation::RRA, AddressingMode::IZX, OpCat::RMW),   //  0x63  RRA X,ind
    (Operation::NOP, AddressingMode::AZP, OpCat::Read),  //  0x64  NOP zpg
    (Operation::ADC, AddressingMode::AZP, OpCat::Read),  //  0x65  ADC zpg
    (Operation::ROR, AddressingMode::AZP, OpCat::RMW),   //  0x66  ROR zpg
    (Operation::RRA, AddressingMode::AZP, OpCat::RMW),   //  0x67  RRA zpg
    (Operation::PLA, AddressingMode::IMP, OpCat::Pop),   //  0x68  PLA impl
    (Operation::ADC, AddressingMode::IMM, OpCat::Read),  //  0x69  ADC #
    (Operation::ROR, AddressingMode::IMP, OpCat::RMW),   //  0x6a  ROR A
    (Operation::ARR, AddressingMode::IMM, OpCat::Read),  //  0x6b  ARR #
    (Operation::JMP, AddressingMode::IND, OpCat::Branch), // 0x6c  JMP ind
    (Operation::ADC, AddressingMode::ABS, OpCat::Read),  //  0x6d  ADC abs
    (Operation::ROR, AddressingMode::ABS, OpCat::RMW),   //  0x6e  ROR abs
    (Operation::RRA, AddressingMode::ABS, OpCat::RMW),   //  0x6f  RRA abs
    (Operation::BVS, AddressingMode::REL, OpCat::Branch), // 0x70  BVS rel
    (Operation::ADC, AddressingMode::IZY, OpCat::Read),  //  0x71  ADC ind,Y
    (Operation::KIL, AddressingMode::IMP, OpCat::Misc),  //  0x72  JAM
    (Operation::RRA, AddressingMode::IZY, OpCat::RMW),   //  0x73  RRA ind,Y
    (Operation::NOP, AddressingMode::ZPX, OpCat::Read),  //  0x74  NOP zpg,X
    (Operation::ADC, AddressingMode::ZPX, OpCat::Read),  //  0x75  ADC zpg,X
    (Operation::ROR, AddressingMode::ZPX, OpCat::RMW),   //  0x76  ROR zpg,X
    (Operation::RRA, AddressingMode::ZPX, OpCat::RMW),   //  0x77  RRA zpg,X
    (Operation::SEI, AddressingMode::IMP, OpCat::Misc),  //  0x78  SEI impl
    (Operation::ADC, AddressingMode::ABY, OpCat::Read),  //  0x79  ADC abs,Y
    (Operation::NOP, AddressingMode::IMP, OpCat::Misc),  //  0x7a  NOP impl
    (Operation::RRA, AddressingMode::ABY, OpCat::RMW),   //  0x7b  RRA abs,Y
    (Operation::NOP, AddressingMode::ABX, OpCat::Read),  //  0x7c  NOP abs,X
    (Operation::ADC, AddressingMode::ABX, OpCat::Read),  //  0x7d  ADC abs,X
    (Operation::ROR, AddressingMode::ABX, OpCat::RMW),   //  0x7e  ROR abs,X
    (Operation::RRA, AddressingMode::ABX, OpCat::RMW),   //  0x7f  RRA abs,X
    (Operation::NOP, AddressingMode::IMM, OpCat::Read),  //  0x80  NOP #
    (Operation::STA, AddressingMode::IZX, OpCat::Write), //  0x81  STA X,ind
    (Operation::NOP, AddressingMode::IMM, OpCat::Read),  //  0x82  NOP #
    (Operation::SAX, AddressingMode::IZX, OpCat::Write), //  0x83  SAX X,ind
    (Operation::STY, AddressingMode::AZP, OpCat::Write), //  0x84  STY zpg
    (Operation::STA, AddressingMode::AZP, OpCat::Write), //  0x85  STA zpg
    (Operation::STX, AddressingMode::AZP, OpCat::Write), //  0x86  STX zpg
    (Operation::SAX, AddressingMode::AZP, OpCat::Write), //  0x87  SAX zpg
    (Operation::DEY, AddressingMode::IMP, OpCat::Misc),  //  0x88  DEY impl
    (Operation::NOP, AddressingMode::IMM, OpCat::Read),  //  0x89  NOP #
    (Operation::TXA, AddressingMode::IMP, OpCat::Misc),  //  0x8a  TXA impl
    (Operation::XAA, AddressingMode::IMM, OpCat::Read),  //  0x8b  ANE #
    (Operation::STY, AddressingMode::ABS, OpCat::Write), //  0x8c  STY abs
    (Operation::STA, AddressingMode::ABS, OpCat::Write), //  0x8d  STA abs
    (Operation::STX, AddressingMode::ABS, OpCat::Write), //  0x8e  STX abs
    (Operation::SAX, AddressingMode::ABS, OpCat::Write), //  0x8f  SAX abs
    (Operation::BCC, AddressingMode::REL, OpCat::Branch), // 0x90  BCC rel
    (Operation::STA, AddressingMode::IZY, OpCat::Write), //  0x91  STA ind,Y
    (Operation::KIL, AddressingMode::IMP, OpCat::Misc),  //  0x92  JAM
    (Operation::SHA, AddressingMode::IZY, OpCat::Yellow), // 0x93  SHA ind,Y
    (Operation::STY, AddressingMode::ZPX, OpCat::Write), //  0x94  STY zpg,X
    (Operation::STA, AddressingMode::ZPX, OpCat::Write), //  0x95  STA zpg,X
    (Operation::STX, AddressingMode::ZPY, OpCat::Write), //  0x96  STX zpg,Y
    (Operation::SAX, AddressingMode::ZPY, OpCat::Write), //  0x97  SAX zpg,Y
    (Operation::TYA, AddressingMode::IMP, OpCat::Misc),  //  0x98  TYA impl
    (Operation::STA, AddressingMode::ABY, OpCat::Write), //  0x99  STA abs,Y
    (Operation::TXS, AddressingMode::IMP, OpCat::Misc),  //  0x9a  TXS impl
    (Operation::TAS, AddressingMode::ABY, OpCat::Yellow), // 0x9b  TAS abs,Y
    (Operation::SHY, AddressingMode::ABX, OpCat::Yellow), // 0x9c  SHY abs,X
    (Operation::STA, AddressingMode::ABX, OpCat::Write), //  0x9d  STA abs,X
    (Operation::SHX, AddressingMode::ABY, OpCat::Yellow), // 0x9e  SHX abs,Y
    (Operation::SHA, AddressingMode::ABY, OpCat::Yellow), // 0x9f  SHA abs,Y
    (Operation::LDY, AddressingMode::IMM, OpCat::Read),  //  0xa0  LDY #
    (Operation::LDA, AddressingMode::IZX, OpCat::Read),  //  0xa1  LDA X,ind
    (Operation::LDX, AddressingMode::IMM, OpCat::Read),  //  0xa2  LDX #
    (Operation::LAX, AddressingMode::IZX, OpCat::Read),  //  0xa3  LAX X,ind
    (Operation::LDY, AddressingMode::AZP, OpCat::Read),  //  0xa4  LDY zpg
    (Operation::LDA, AddressingMode::AZP, OpCat::Read),  //  0xa5  LDA zpg
    (Operation::LDX, AddressingMode::AZP, OpCat::Read),  //  0xa6  LDX zpg
    (Operation::LAX, AddressingMode::AZP, OpCat::Read),  //  0xa7  LAX zpg
    (Operation::TAY, AddressingMode::IMP, OpCat::Misc),  //  0xa8  TAY impl
    (Operation::LDA, AddressingMode::IMM, OpCat::Read),  //  0xa9  LDA #
    (Operation::TAX, AddressingMode::IMP, OpCat::Misc),  //  0xaa  TAX impl
    (Operation::LAX, AddressingMode::IMM, OpCat::Read),  //  0xab  LXA #
    (Operation::LDY, AddressingMode::ABS, OpCat::Read),  //  0xac  LDY abs
    (Operation::LDA, AddressingMode::ABS, OpCat::Read),  //  0xad  LDA abs
    (Operation::LDX, AddressingMode::ABS, OpCat::Read),  //  0xae  LDX abs
    (Operation::LAX, AddressingMode::ABS, OpCat::Read),  //  0xaf  LAX abs
    (Operation::BCS, AddressingMode::REL, OpCat::Branch), // 0xb0  BCS rel
    (Operation::LDA, AddressingMode::IZY, OpCat::Read),  //  0xb1  LDA ind,Y
    (Operation::KIL, AddressingMode::IMP, OpCat::Misc),  //  0xb2  JAM
    (Operation::LAX, AddressingMode::IZY, OpCat::Read),  //  0xb3  LAX ind,Y
    (Operation::LDY, AddressingMode::ZPX, OpCat::Read),  //  0xb4  LDY zpg,X
    (Operation::LDA, AddressingMode::ZPX, OpCat::Read),  //  0xb5  LDA zpg,X
    (Operation::LDX, AddressingMode::ZPY, OpCat::Read),  //  0xb6  LDX zpg,Y
    (Operation::LAX, AddressingMode::ZPY, OpCat::Read),  //  0xb7  LAX zpg,Y
    (Operation::CLV, AddressingMode::IMP, OpCat::Misc),  //  0xb8  CLV impl
    (Operation::LDA, AddressingMode::ABY, OpCat::Read),  //  0xb9  LDA abs,Y
    (Operation::TSX, AddressingMode::IMP, OpCat::Misc),  //  0xba  TSX impl
    (Operation::LAS, AddressingMode::ABY, OpCat::Read),  //  0xbb  LAS abs,Y
    (Operation::LDY, AddressingMode::ABX, OpCat::Read),  //  0xbc  LDY abs,X
    (Operation::LDA, AddressingMode::ABX, OpCat::Read),  //  0xbd  LDA abs,X
    (Operation::LDX, AddressingMode::ABY, OpCat::Read),  //  0xbe  LDX abs,Y
    (Operation::LAX, AddressingMode::ABY, OpCat::Read),  //  0xbf  LAX abs,Y
    (Operation::CPY, AddressingMode::IMM, OpCat::Read),  //  0xc0  CPY #
    (Operation::CMP, AddressingMode::IZX, OpCat::Read),  //  0xc1  CMP X,ind
    (Operation::NOP, AddressingMode::IMM, OpCat::Read),  //  0xc2  NOP #
    (Operation::DCP, AddressingMode::IZX, OpCat::RMW),   //  0xc3  DCP X,ind
    (Operation::CPY, AddressingMode::AZP, OpCat::Read),  //  0xc4  CPY zpg
    (Operation::CMP, AddressingMode::AZP, OpCat::Read),  //  0xc5  CMP zpg
    (Operation::DEC, AddressingMode::AZP, OpCat::RMW),   //  0xc6  DEC zpg
    (Operation::DCP, AddressingMode::AZP, OpCat::RMW),   //  0xc7  DCP zpg
    (Operation::INY, AddressingMode::IMP, OpCat::Misc),  //  0xc8  INY impl
    (Operation::CMP, AddressingMode::IMM, OpCat::Read),  //  0xc9  CMP #
    (Operation::DEX, AddressingMode::IMP, OpCat::Misc),  //  0xca  DEX impl
    (Operation::SBX, AddressingMode::IMM, OpCat::Read),  //  0xcb  SBX #
    (Operation::CPY, AddressingMode::ABS, OpCat::Read),  //  0xcc  CPY abs
    (Operation::CMP, AddressingMode::ABS, OpCat::Read),  //  0xcd  CMP abs
    (Operation::DEC, AddressingMode::ABS, OpCat::RMW),   //  0xce  DEC abs
    (Operation::DCP, AddressingMode::ABS, OpCat::RMW),   //  0xcf  DCP abs
    (Operation::BNE, AddressingMode::REL, OpCat::Branch), // 0xd0  BNE rel
    (Operation::CMP, AddressingMode::IZY, OpCat::Read),  //  0xd1  CMP ind,Y
    (Operation::KIL, AddressingMode::IMP, OpCat::Misc),  //  0xd2  JAM
    (Operation::DCP, AddressingMode::IZY, OpCat::RMW),   //  0xd3  DCP ind,Y
    (Operation::NOP, AddressingMode::ZPX, OpCat::Read),  //  0xd4  NOP zpg,X
    (Operation::CMP, AddressingMode::ZPX, OpCat::Read),  //  0xd5  CMP zpg,X
    (Operation::DEC, AddressingMode::ZPX, OpCat::RMW),   //  0xd6  DEC zpg,X
    (Operation::DCP, AddressingMode::ZPX, OpCat::RMW),   //  0xd7  DCP zpg,X
    (Operation::CLD, AddressingMode::IMP, OpCat::Misc),  //  0xd8  CLD impl
    (Operation::CMP, AddressingMode::ABY, OpCat::Read),  //  0xd9  CMP abs,Y
    (Operation::NOP, AddressingMode::IMP, OpCat::Misc),  //  0xda  NOP impl
    (Operation::DCP, AddressingMode::ABY, OpCat::RMW),   //  0xdb  DCP abs,Y
    (Operation::NOP, AddressingMode::ABX, OpCat::Read),  //  0xdc  NOP abs,X
    (Operation::CMP, AddressingMode::ABX, OpCat::Read),  //  0xdd  CMP abs,X
    (Operation::DEC, AddressingMode::ABX, OpCat::RMW),   //  0xde  DEC abs,X
    (Operation::DCP, AddressingMode::ABX, OpCat::RMW),   //  0xdf  DCP abs,X
    (Operation::CPX, AddressingMode::IMM, OpCat::Read),  //  0xe0  CPX #
    (Operation::SBC, AddressingMode::IZX, OpCat::Read),  //  0xe1  SBC X,ind
    (Operation::NOP, AddressingMode::IMM, OpCat::Read),  //  0xe2  NOP #
    (Operation::ISC, AddressingMode::IZX, OpCat::RMW),   //  0xe3  ISC X,ind
    (Operation::CPX, AddressingMode::AZP, OpCat::Read),  //  0xe4  CPX zpg
    (Operation::SBC, AddressingMode::AZP, OpCat::Read),  //  0xe5  SBC zpg
    (Operation::INC, AddressingMode::AZP, OpCat::RMW),   //  0xe6  INC zpg
    (Operation::ISC, AddressingMode::AZP, OpCat::RMW),   //  0xe7  ISC zpg
    (Operation::INX, AddressingMode::IMP, OpCat::Misc),  //  0xe8  INX impl
    (Operation::SBC, AddressingMode::IMM, OpCat::Read),  //  0xe9  SBC #
    (Operation::NOP, AddressingMode::IMP, OpCat::Misc),  //  0xea  NOP impl
    (Operation::SBC, AddressingMode::IMM, OpCat::Read),  //  0xeb  USBC #
    (Operation::CPX, AddressingMode::ABS, OpCat::Read),  //  0xec  CPX abs
    (Operation::SBC, AddressingMode::ABS, OpCat::Read),  //  0xed  SBC abs
    (Operation::INC, AddressingMode::ABS, OpCat::RMW),   //  0xee  INC abs
    (Operation::ISC, AddressingMode::ABS, OpCat::RMW),   //  0xef  ISC abs
    (Operation::BEQ, AddressingMode::REL, OpCat::Branch), // 0xf0  BEQ rel
    (Operation::SBC, AddressingMode::IZY, OpCat::Read),  //  0xf1  SBC ind,Y
    (Operation::KIL, AddressingMode::IMP, OpCat::Misc),  //  0xf2  JAM
    (Operation::ISC, AddressingMode::IZY, OpCat::RMW),   //  0xf3  ISC ind,Y
    (Operation::NOP, AddressingMode::ZPX, OpCat::Read),  //  0xf4  NOP zpg,X
    (Operation::SBC, AddressingMode::ZPX, OpCat::Read),  //  0xf5  SBC zpg,X
    (Operation::INC, AddressingMode::ZPX, OpCat::RMW),   //  0xf6  INC zpg,X
    (Operation::ISC, AddressingMode::ZPX, OpCat::RMW),   //  0xf7  ISC zpg,X
    (Operation::SED, AddressingMode::IMP, OpCat::Misc),  //  0xf8  SED impl
    (Operation::SBC, AddressingMode::ABY, OpCat::Read),  //  0xf9  SBC abs,Y
    (Operation::NOP, AddressingMode::IMP, OpCat::Misc),  //  0xfa  NOP impl
    (Operation::ISC, AddressingMode::ABY, OpCat::RMW),   //  0xfb  ISC abs,Y
    (Operation::NOP, AddressingMode::ABX, OpCat::Read),  //  0xfc  NOP abs,X
    (Operation::SBC, AddressingMode::ABX, OpCat::Read),  //  0xfd  SBC abs,X
    (Operation::INC, AddressingMode::ABX, OpCat::RMW),   //  0xfe  INC abs,X
    (Operation::ISC, AddressingMode::ABX, OpCat::RMW),   //  0xff  ISC abs,X
];

pub fn build_opcode_table() -> HashMap<(Operation, AddressingMode), u8> {
    GRID.into_iter()
        .enumerate()
        .map(|(i, (o, a, _))| ((o, a), i as u8))
        .collect()
}
