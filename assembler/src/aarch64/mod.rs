use bitfield_struct::bitfield;

pub type OpCode = u32;

// bitflags! {
//     #[derive(Debug)]
//     pub struct TargetRegisters: u8 {
//         const REG0 = 0;
//         const STACK_POINTER = 0x1f;
//     }
// }

#[derive(Debug)]
#[repr(u8)]
pub enum TargetRegister {
    Reg0 = 0,
    Reg1 = 1,
    Reg30 = 30,
}

impl TargetRegister {
    const fn from_bits(value: u8) -> Self {
        match value {
            0 => Self::Reg0,
            _ => Self::Reg0,
        }
    }

    const fn into_bits(self) -> u8 {
        self as _
    }
}

// pub const STACK_POINTER: u8 = 0b11111;

// #[repr(u8)]
// pub enum GeneralOrStack {
//     General(GeneralRegister),
//     Stack = STACK_POINTER,
// }

// impl GeneralOrStack {
//     const fn from_bits(value: u8) -> Self {
//         match value {
//             0 => Self::Reg0,
//             _ => Self::Reg0,
//         }
//     }
// }

// #[derive(Debug, Clone, Copy)]
// pub enum Mode {
//     Bit32,
//     Bit64,
// }

pub const NOP_CODE: u32 = 0xD503201F;

/// https://developer.arm.com/documentation/ddi0602/2021-12/Base-Instructions/ADD--immediate---Add--immediate--?lang=en
#[bitfield(u32)]
pub struct AddImmediate {
    #[bits(5)]
    pub source: TargetRegister,
    #[bits(5)]
    pub destination: TargetRegister,

    #[bits(12)]
    pub immediate: u16,

    #[bits(9, default = Self::CODE, access = RO)]
    code: u16,

    pub high_bitcount: bool,
}

impl AddImmediate {
    pub const CODE: u16 = 0b01000100;
}

/// https://developer.arm.com/documentation/ddi0602/2021-12/Base-Instructions/RET--Return-from-subroutine-?lang=en
#[bitfield(u32)]
pub struct ReturnSubroutine {
    #[bits(5, default = 0)]
    r_m: u8,
    #[bits(5, default = TargetRegister::Reg30)]
    branch_to: TargetRegister,

    #[bits(22, default = Self::CODE, access = RO)]
    code: u32,
}

impl ReturnSubroutine {
    pub const CODE: u32 = 0b1101011001011111000000;
}

// impl AddImmediate {
//     pub const fn opcode(
//         target: TargetRegister,
//         source: TargetRegister,
//         immediate: u16,
//         high_bitcount: bool,
//     ) -> Self {
//         Self {}
//     }
// }

// #[repr(u32)]
// pub enum Instruction {
//     NOP = 0xD503201F,
// }

// pub fn generate_instructions() -> Vec<u32> {
//     let mut instructions = Vec::new();
// }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_add() {
        let ins = AddImmediate::new()
            .with_high_bitcount(false)
            .with_immediate(10)
            .with_source(TargetRegister::Reg0)
            .with_destination(TargetRegister::Reg1);

        similar_asserts::assert_eq!(
            format!("{:b}", ins.into_bits()),
            format!("{:b}", 0x11002820)
        );
    }

    #[test]
    fn test_ret() {
        let ins = ReturnSubroutine::new();

        similar_asserts::assert_eq!(
            format!("{:b}", ins.into_bits()),
            format!("{:b}", 0xD65F03C0u32)
        );
    }
}
