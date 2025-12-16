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
    (Operation::BRK, AddressingMode::IMP, OpCat::Break), // BRK impl
    (Operation::ORA, AddressingMode::IZX, OpCat::Read),  // ORA X,ind
    (Operation::KIL, AddressingMode::IMP, OpCat::Misc),  // JAM
    (Operation::SLO, AddressingMode::IZX, OpCat::RMW),   // SLO X,ind
    (Operation::NOP, AddressingMode::AZP, OpCat::Read),  // NOP zpg
    (Operation::ORA, AddressingMode::AZP, OpCat::Read),  // ORA zpg
    (Operation::ASL, AddressingMode::AZP, OpCat::RMW),   // ASL zpg
    (Operation::SLO, AddressingMode::AZP, OpCat::RMW),   // SLO zpg
    (Operation::PHP, AddressingMode::IMP, OpCat::Push),  // PHP impl
    (Operation::ORA, AddressingMode::IMM, OpCat::Read),  // ORA #
    (Operation::ASL, AddressingMode::IMP, OpCat::RMW),   // ASL A
    (Operation::ANC, AddressingMode::IMM, OpCat::Read),  // ANC #
    (Operation::NOP, AddressingMode::ABS, OpCat::Read),  // NOP abs
    (Operation::ORA, AddressingMode::ABS, OpCat::Read),  // ORA abs
    (Operation::ASL, AddressingMode::ABS, OpCat::RMW),   // ASL abs
    (Operation::SLO, AddressingMode::ABS, OpCat::RMW),   // SLO abs
    (Operation::BPL, AddressingMode::REL, OpCat::Branch), // BPL rel
    (Operation::ORA, AddressingMode::IZY, OpCat::Read),  // ORA ind,Y
    (Operation::KIL, AddressingMode::IMP, OpCat::Misc),  // JAM
    (Operation::SLO, AddressingMode::IZY, OpCat::RMW),   // SLO ind,Y
    (Operation::NOP, AddressingMode::ZPX, OpCat::Read),  // NOP zpg,X
    (Operation::ORA, AddressingMode::ZPX, OpCat::Read),  // ORA zpg,X
    (Operation::ASL, AddressingMode::ZPX, OpCat::RMW),   // ASL zpg,X
    (Operation::SLO, AddressingMode::ZPX, OpCat::RMW),   // SLO zpg,X
    (Operation::CLC, AddressingMode::IMP, OpCat::Misc),  // CLC impl
    (Operation::ORA, AddressingMode::ABY, OpCat::Read),  // ORA abs,Y
    (Operation::NOP, AddressingMode::IMP, OpCat::Misc),  // NOP impl
    (Operation::SLO, AddressingMode::ABY, OpCat::RMW),   // SLO abs,Y
    (Operation::NOP, AddressingMode::ABX, OpCat::Read),  // NOP abs,X
    (Operation::ORA, AddressingMode::ABX, OpCat::Read),  // ORA abs,X
    (Operation::ASL, AddressingMode::ABX, OpCat::RMW),   // ASL abs,X
    (Operation::SLO, AddressingMode::ABX, OpCat::RMW),   // SLO abs,X
    (Operation::JSR, AddressingMode::ABS, OpCat::Call),  // JSR abs
    (Operation::AND, AddressingMode::IZX, OpCat::Read),  // AND X,ind
    (Operation::KIL, AddressingMode::IMP, OpCat::Misc),  // JAM
    (Operation::RLA, AddressingMode::IZX, OpCat::RMW),   // RLA X,ind
    (Operation::BIT, AddressingMode::AZP, OpCat::Read),  // BIT zpg
    (Operation::AND, AddressingMode::AZP, OpCat::Read),  // AND zpg
    (Operation::ROL, AddressingMode::AZP, OpCat::RMW),   // ROL zpg
    (Operation::RLA, AddressingMode::AZP, OpCat::RMW),   // RLA zpg
    (Operation::PLP, AddressingMode::IMP, OpCat::Pop),   // PLP impl
    (Operation::AND, AddressingMode::IMM, OpCat::Read),  // AND #
    (Operation::ROL, AddressingMode::IMP, OpCat::RMW),   // ROL A
    (Operation::ANC, AddressingMode::IMM, OpCat::Read),  // ANC #
    (Operation::BIT, AddressingMode::ABS, OpCat::Read),  // BIT abs
    (Operation::AND, AddressingMode::ABS, OpCat::Read),  // AND abs
    (Operation::ROL, AddressingMode::ABS, OpCat::RMW),   // ROL abs
    (Operation::RLA, AddressingMode::ABS, OpCat::RMW),   // RLA abs
    (Operation::BMI, AddressingMode::REL, OpCat::Branch), // BMI rel
    (Operation::AND, AddressingMode::IZY, OpCat::Read),  // AND ind,Y
    (Operation::KIL, AddressingMode::IMP, OpCat::Misc),  // JAM
    (Operation::RLA, AddressingMode::IZY, OpCat::RMW),   // RLA ind,Y
    (Operation::NOP, AddressingMode::ZPX, OpCat::Read),  // NOP zpg,X
    (Operation::AND, AddressingMode::ZPX, OpCat::Read),  // AND zpg,X
    (Operation::ROL, AddressingMode::ZPX, OpCat::RMW),   // ROL zpg,X
    (Operation::RLA, AddressingMode::ZPX, OpCat::RMW),   // RLA zpg,X
    (Operation::SEC, AddressingMode::IMP, OpCat::Misc),  // SEC impl
    (Operation::AND, AddressingMode::ABY, OpCat::Read),  // AND abs,Y
    (Operation::NOP, AddressingMode::IMP, OpCat::Misc),  // NOP impl
    (Operation::RLA, AddressingMode::ABY, OpCat::RMW),   // RLA abs,Y
    (Operation::NOP, AddressingMode::ABX, OpCat::Read),  // NOP abs,X
    (Operation::AND, AddressingMode::ABX, OpCat::Read),  // AND abs,X
    (Operation::ROL, AddressingMode::ABX, OpCat::RMW),   // ROL abs,X
    (Operation::RLA, AddressingMode::ABX, OpCat::RMW),   // RLA abs,X
    (Operation::RTI, AddressingMode::IMP, OpCat::RTI),   // RTI impl
    (Operation::EOR, AddressingMode::IZX, OpCat::Read),  // EOR X,ind
    (Operation::KIL, AddressingMode::IMP, OpCat::Misc),  // JAM
    (Operation::SRE, AddressingMode::IZX, OpCat::RMW),   // SRE X,ind
    (Operation::NOP, AddressingMode::AZP, OpCat::Read),  // NOP zpg
    (Operation::EOR, AddressingMode::AZP, OpCat::Read),  // EOR zpg
    (Operation::LSR, AddressingMode::AZP, OpCat::RMW),   // LSR zpg
    (Operation::SRE, AddressingMode::AZP, OpCat::RMW),   // SRE zpg
    (Operation::PHA, AddressingMode::IMP, OpCat::Push),  // PHA impl
    (Operation::EOR, AddressingMode::IMM, OpCat::Read),  // EOR #
    (Operation::LSR, AddressingMode::IMP, OpCat::RMW),   // LSR A
    (Operation::ALR, AddressingMode::IMM, OpCat::Read),  // ALR #
    (Operation::JMP, AddressingMode::ABS, OpCat::Branch), // JMP abs
    (Operation::EOR, AddressingMode::ABS, OpCat::Read),  // EOR abs
    (Operation::LSR, AddressingMode::ABS, OpCat::RMW),   // LSR abs
    (Operation::SRE, AddressingMode::ABS, OpCat::RMW),   // SRE abs
    (Operation::BVC, AddressingMode::REL, OpCat::Branch), // BVC rel
    (Operation::EOR, AddressingMode::IZY, OpCat::Read),  // EOR ind,Y
    (Operation::KIL, AddressingMode::IMP, OpCat::Misc),  // JAM
    (Operation::SRE, AddressingMode::IZY, OpCat::RMW),   // SRE ind,Y
    (Operation::NOP, AddressingMode::ZPX, OpCat::Read),  // NOP zpg,X
    (Operation::EOR, AddressingMode::ZPX, OpCat::Read),  // EOR zpg,X
    (Operation::LSR, AddressingMode::ZPX, OpCat::RMW),   // LSR zpg,X
    (Operation::SRE, AddressingMode::ZPX, OpCat::RMW),   // SRE zpg,X
    (Operation::CLI, AddressingMode::IMP, OpCat::Misc),  // CLI impl
    (Operation::EOR, AddressingMode::ABY, OpCat::Read),  // EOR abs,Y
    (Operation::NOP, AddressingMode::IMP, OpCat::Misc),  // NOP impl
    (Operation::SRE, AddressingMode::ABY, OpCat::RMW),   // SRE abs,Y
    (Operation::NOP, AddressingMode::ABX, OpCat::Read),  // NOP abs,X
    (Operation::EOR, AddressingMode::ABX, OpCat::Read),  // EOR abs,X
    (Operation::LSR, AddressingMode::ABX, OpCat::RMW),   // LSR abs,X
    (Operation::SRE, AddressingMode::ABX, OpCat::RMW),   // SRE abs,X
    (Operation::RTS, AddressingMode::IMP, OpCat::Return), // RTS impl
    (Operation::ADC, AddressingMode::IZX, OpCat::Read),  // ADC X,ind
    (Operation::KIL, AddressingMode::IMP, OpCat::Misc),  // JAM
    (Operation::RRA, AddressingMode::IZX, OpCat::RMW),   // RRA X,ind
    (Operation::NOP, AddressingMode::AZP, OpCat::Read),  // NOP zpg
    (Operation::ADC, AddressingMode::AZP, OpCat::Read),  // ADC zpg
    (Operation::ROR, AddressingMode::AZP, OpCat::RMW),   // ROR zpg
    (Operation::RRA, AddressingMode::AZP, OpCat::RMW),   // RRA zpg
    (Operation::PLA, AddressingMode::IMP, OpCat::Pop),   // PLA impl
    (Operation::ADC, AddressingMode::IMM, OpCat::Read),  // ADC #
    (Operation::ROR, AddressingMode::IMP, OpCat::RMW),   // ROR A
    (Operation::ARR, AddressingMode::IMM, OpCat::Read),  // ARR #
    (Operation::JMP, AddressingMode::IND, OpCat::Branch), // JMP ind
    (Operation::ADC, AddressingMode::ABS, OpCat::Read),  // ADC abs
    (Operation::ROR, AddressingMode::ABS, OpCat::RMW),   // ROR abs
    (Operation::RRA, AddressingMode::ABS, OpCat::RMW),   // RRA abs
    (Operation::BVS, AddressingMode::REL, OpCat::Branch), // BVS rel
    (Operation::ADC, AddressingMode::IZY, OpCat::Read),  // ADC ind,Y
    (Operation::KIL, AddressingMode::IMP, OpCat::Misc),  // JAM
    (Operation::RRA, AddressingMode::IZY, OpCat::RMW),   // RRA ind,Y
    (Operation::NOP, AddressingMode::ZPX, OpCat::Read),  // NOP zpg,X
    (Operation::ADC, AddressingMode::ZPX, OpCat::Read),  // ADC zpg,X
    (Operation::ROR, AddressingMode::ZPX, OpCat::RMW),   // ROR zpg,X
    (Operation::RRA, AddressingMode::ZPX, OpCat::RMW),   // RRA zpg,X
    (Operation::SEI, AddressingMode::IMP, OpCat::Misc),  // SEI impl
    (Operation::ADC, AddressingMode::ABY, OpCat::Read),  // ADC abs,Y
    (Operation::NOP, AddressingMode::IMP, OpCat::Misc),  // NOP impl
    (Operation::RRA, AddressingMode::ABY, OpCat::RMW),   // RRA abs,Y
    (Operation::NOP, AddressingMode::ABX, OpCat::Read),  // NOP abs,X
    (Operation::ADC, AddressingMode::ABX, OpCat::Read),  // ADC abs,X
    (Operation::ROR, AddressingMode::ABX, OpCat::RMW),   // ROR abs,X
    (Operation::RRA, AddressingMode::ABX, OpCat::RMW),   // RRA abs,X
    (Operation::NOP, AddressingMode::IMM, OpCat::Read),  // NOP #
    (Operation::STA, AddressingMode::IZX, OpCat::Write), // STA X,ind
    (Operation::NOP, AddressingMode::IMM, OpCat::Read),  // NOP #
    (Operation::SAX, AddressingMode::IZX, OpCat::Write), // SAX X,ind
    (Operation::STY, AddressingMode::AZP, OpCat::Write), // STY zpg
    (Operation::STA, AddressingMode::AZP, OpCat::Write), // STA zpg
    (Operation::STX, AddressingMode::AZP, OpCat::Write), // STX zpg
    (Operation::SAX, AddressingMode::AZP, OpCat::Write), // SAX zpg
    (Operation::DEY, AddressingMode::IMP, OpCat::Misc),  // DEY impl
    (Operation::NOP, AddressingMode::IMM, OpCat::Read),  // NOP #
    (Operation::TXA, AddressingMode::IMP, OpCat::Misc),  // TXA impl
    (Operation::XAA, AddressingMode::IMM, OpCat::Read),  // ANE #
    (Operation::STY, AddressingMode::ABS, OpCat::Write), // STY abs
    (Operation::STA, AddressingMode::ABS, OpCat::Write), // STA abs
    (Operation::STX, AddressingMode::ABS, OpCat::Write), // STX abs
    (Operation::SAX, AddressingMode::ABS, OpCat::Write), // SAX abs
    (Operation::BCC, AddressingMode::REL, OpCat::Branch), // BCC rel
    (Operation::STA, AddressingMode::IZY, OpCat::Write), // STA ind,Y
    (Operation::KIL, AddressingMode::IMP, OpCat::Misc),  // JAM
    (Operation::SHA, AddressingMode::IZY, OpCat::Yellow), // SHA ind,Y
    (Operation::STY, AddressingMode::ZPX, OpCat::Write), // STY zpg,X
    (Operation::STA, AddressingMode::ZPX, OpCat::Write), // STA zpg,X
    (Operation::STX, AddressingMode::ZPY, OpCat::Write), // STX zpg,Y
    (Operation::SAX, AddressingMode::ZPY, OpCat::Write), // SAX zpg,Y
    (Operation::TYA, AddressingMode::IMP, OpCat::Misc),  // TYA impl
    (Operation::STA, AddressingMode::ABY, OpCat::Write), // STA abs,Y
    (Operation::TXS, AddressingMode::IMP, OpCat::Misc),  // TXS impl
    (Operation::TAS, AddressingMode::ABY, OpCat::Yellow), // TAS abs,Y
    (Operation::SHY, AddressingMode::ABX, OpCat::Yellow), // SHY abs,X
    (Operation::STA, AddressingMode::ABX, OpCat::Write), // STA abs,X
    (Operation::SHX, AddressingMode::ABY, OpCat::Yellow), // SHX abs,Y
    (Operation::SHA, AddressingMode::ABY, OpCat::Yellow), // SHA abs,Y
    (Operation::LDY, AddressingMode::IMM, OpCat::Read),  // LDY #
    (Operation::LDA, AddressingMode::IZX, OpCat::Read),  // LDA X,ind
    (Operation::LDX, AddressingMode::IMM, OpCat::Read),  // LDX #
    (Operation::LAX, AddressingMode::IZX, OpCat::Read),  // LAX X,ind
    (Operation::LDY, AddressingMode::AZP, OpCat::Read),  // LDY zpg
    (Operation::LDA, AddressingMode::AZP, OpCat::Read),  // LDA zpg
    (Operation::LDX, AddressingMode::AZP, OpCat::Read),  // LDX zpg
    (Operation::LAX, AddressingMode::AZP, OpCat::Read),  // LAX zpg
    (Operation::TAY, AddressingMode::IMP, OpCat::Misc),  // TAY impl
    (Operation::LDA, AddressingMode::IMM, OpCat::Read),  // LDA #
    (Operation::TAX, AddressingMode::IMP, OpCat::Misc),  // TAX impl
    (Operation::LAX, AddressingMode::IMM, OpCat::Read),  // LXA #
    (Operation::LDY, AddressingMode::ABS, OpCat::Read),  // LDY abs
    (Operation::LDA, AddressingMode::ABS, OpCat::Read),  // LDA abs
    (Operation::LDX, AddressingMode::ABS, OpCat::Read),  // LDX abs
    (Operation::LAX, AddressingMode::ABS, OpCat::Read),  // LAX abs
    (Operation::BCS, AddressingMode::REL, OpCat::Branch), // BCS rel
    (Operation::LDA, AddressingMode::IZY, OpCat::Read),  // LDA ind,Y
    (Operation::KIL, AddressingMode::IMP, OpCat::Misc),  // JAM
    (Operation::LAX, AddressingMode::IZY, OpCat::Read),  // LAX ind,Y
    (Operation::LDY, AddressingMode::ZPX, OpCat::Read),  // LDY zpg,X
    (Operation::LDA, AddressingMode::ZPX, OpCat::Read),  // LDA zpg,X
    (Operation::LDX, AddressingMode::ZPY, OpCat::Read),  // LDX zpg,Y
    (Operation::LAX, AddressingMode::ZPY, OpCat::Read),  // LAX zpg,Y
    (Operation::CLV, AddressingMode::IMP, OpCat::Misc),  // CLV impl
    (Operation::LDA, AddressingMode::ABY, OpCat::Read),  // LDA abs,Y
    (Operation::TSX, AddressingMode::IMP, OpCat::Misc),  // TSX impl
    (Operation::LAS, AddressingMode::ABY, OpCat::Read),  // LAS abs,Y
    (Operation::LDY, AddressingMode::ABX, OpCat::Read),  // LDY abs,X
    (Operation::LDA, AddressingMode::ABX, OpCat::Read),  // LDA abs,X
    (Operation::LDX, AddressingMode::ABY, OpCat::Read),  // LDX abs,Y
    (Operation::LAX, AddressingMode::ABY, OpCat::Read),  // LAX abs,Y
    (Operation::CPY, AddressingMode::IMM, OpCat::Read),  // CPY #
    (Operation::CMP, AddressingMode::IZX, OpCat::Read),  // CMP X,ind
    (Operation::NOP, AddressingMode::IMM, OpCat::Read),  // NOP #
    (Operation::DCP, AddressingMode::IZX, OpCat::RMW),   // DCP X,ind
    (Operation::CPY, AddressingMode::AZP, OpCat::Read),  // CPY zpg
    (Operation::CMP, AddressingMode::AZP, OpCat::Read),  // CMP zpg
    (Operation::DEC, AddressingMode::AZP, OpCat::RMW),   // DEC zpg
    (Operation::DCP, AddressingMode::AZP, OpCat::RMW),   // DCP zpg
    (Operation::INY, AddressingMode::IMP, OpCat::Misc),  // INY impl
    (Operation::CMP, AddressingMode::IMM, OpCat::Read),  // CMP #
    (Operation::DEX, AddressingMode::IMP, OpCat::Misc),  // DEX impl
    (Operation::SBX, AddressingMode::IMM, OpCat::Read),  // SBX #
    (Operation::CPY, AddressingMode::ABS, OpCat::Read),  // CPY abs
    (Operation::CMP, AddressingMode::ABS, OpCat::Read),  // CMP abs
    (Operation::DEC, AddressingMode::ABS, OpCat::RMW),   // DEC abs
    (Operation::DCP, AddressingMode::ABS, OpCat::RMW),   // DCP abs
    (Operation::BNE, AddressingMode::REL, OpCat::Branch), // BNE rel
    (Operation::CMP, AddressingMode::IZY, OpCat::Read),  // CMP ind,Y
    (Operation::KIL, AddressingMode::IMP, OpCat::Misc),  // JAM
    (Operation::DCP, AddressingMode::IZY, OpCat::RMW),   // DCP ind,Y
    (Operation::NOP, AddressingMode::ZPX, OpCat::Read),  // NOP zpg,X
    (Operation::CMP, AddressingMode::ZPX, OpCat::Read),  // CMP zpg,X
    (Operation::DEC, AddressingMode::ZPX, OpCat::RMW),   // DEC zpg,X
    (Operation::DCP, AddressingMode::ZPX, OpCat::RMW),   // DCP zpg,X
    (Operation::CLD, AddressingMode::IMP, OpCat::Misc),  // CLD impl
    (Operation::CMP, AddressingMode::ABY, OpCat::Read),  // CMP abs,Y
    (Operation::NOP, AddressingMode::IMP, OpCat::Misc),  // NOP impl
    (Operation::DCP, AddressingMode::ABY, OpCat::RMW),   // DCP abs,Y
    (Operation::NOP, AddressingMode::ABX, OpCat::Read),  // NOP abs,X
    (Operation::CMP, AddressingMode::ABX, OpCat::Read),  // CMP abs,X
    (Operation::DEC, AddressingMode::ABX, OpCat::RMW),   // DEC abs,X
    (Operation::DCP, AddressingMode::ABX, OpCat::RMW),   // DCP abs,X
    (Operation::CPX, AddressingMode::IMM, OpCat::Read),  // CPX #
    (Operation::SBC, AddressingMode::IZX, OpCat::Read),  // SBC X,ind
    (Operation::NOP, AddressingMode::IMM, OpCat::Read),  // NOP #
    (Operation::ISC, AddressingMode::IZX, OpCat::RMW),   // ISC X,ind
    (Operation::CPX, AddressingMode::AZP, OpCat::Read),  // CPX zpg
    (Operation::SBC, AddressingMode::AZP, OpCat::Read),  // SBC zpg
    (Operation::INC, AddressingMode::AZP, OpCat::RMW),   // INC zpg
    (Operation::ISC, AddressingMode::AZP, OpCat::RMW),   // ISC zpg
    (Operation::INX, AddressingMode::IMP, OpCat::Misc),  // INX impl
    (Operation::SBC, AddressingMode::IMM, OpCat::Read),  // SBC #
    (Operation::NOP, AddressingMode::IMP, OpCat::Misc),  // NOP impl
    (Operation::SBC, AddressingMode::IMM, OpCat::Read),  // USBC #
    (Operation::CPX, AddressingMode::ABS, OpCat::Read),  // CPX abs
    (Operation::SBC, AddressingMode::ABS, OpCat::Read),  // SBC abs
    (Operation::INC, AddressingMode::ABS, OpCat::RMW),   // INC abs
    (Operation::ISC, AddressingMode::ABS, OpCat::RMW),   // ISC abs
    (Operation::BEQ, AddressingMode::REL, OpCat::Branch), // BEQ rel
    (Operation::SBC, AddressingMode::IZY, OpCat::Read),  // SBC ind,Y
    (Operation::KIL, AddressingMode::IMP, OpCat::Misc),  // JAM
    (Operation::ISC, AddressingMode::IZY, OpCat::RMW),   // ISC ind,Y
    (Operation::NOP, AddressingMode::ZPX, OpCat::Read),  // NOP zpg,X
    (Operation::SBC, AddressingMode::ZPX, OpCat::Read),  // SBC zpg,X
    (Operation::INC, AddressingMode::ZPX, OpCat::RMW),   // INC zpg,X
    (Operation::ISC, AddressingMode::ZPX, OpCat::RMW),   // ISC zpg,X
    (Operation::SED, AddressingMode::IMP, OpCat::Misc),  // SED impl
    (Operation::SBC, AddressingMode::ABY, OpCat::Read),  // SBC abs,Y
    (Operation::NOP, AddressingMode::IMP, OpCat::Misc),  // NOP impl
    (Operation::ISC, AddressingMode::ABY, OpCat::RMW),   // ISC abs,Y
    (Operation::NOP, AddressingMode::ABX, OpCat::Read),  // NOP abs,X
    (Operation::SBC, AddressingMode::ABX, OpCat::Read),  // SBC abs,X
    (Operation::INC, AddressingMode::ABX, OpCat::RMW),   // INC abs,X
    (Operation::ISC, AddressingMode::ABX, OpCat::RMW),   // ISC abs,X
];

pub fn build_opcode_table() -> HashMap<(Operation, AddressingMode), u8> {
    GRID.into_iter()
        .enumerate()
        .map(|(i, (o, a, _))| ((o, a), i as u8))
        .collect()
}
