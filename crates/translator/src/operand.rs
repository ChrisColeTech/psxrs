use iced_x86::{Instruction, OpKind, Register};

use crate::TranslateError;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RegPart {
    pub index: usize,
    pub width: u32,
    pub shift: u32,
}

pub fn register(reg: Register, ip: u64) -> Result<RegPart, TranslateError> {
    let number = reg as usize;
    let (index, width, shift) = match reg {
        Register::AL => (0, 8, 0),
        Register::CL => (1, 8, 0),
        Register::DL => (2, 8, 0),
        Register::BL => (3, 8, 0),
        Register::AH => (0, 8, 8),
        Register::CH => (1, 8, 8),
        Register::DH => (2, 8, 8),
        Register::BH => (3, 8, 8),
        _ if (Register::AX as usize..=Register::R15W as usize).contains(&number) => {
            (number - Register::AX as usize, 16, 0)
        }
        _ if (Register::EAX as usize..=Register::R15D as usize).contains(&number) => {
            (number - Register::EAX as usize, 32, 0)
        }
        _ if (Register::RAX as usize..=Register::R15 as usize).contains(&number) => {
            (number - Register::RAX as usize, 64, 0)
        }
        _ if (Register::SPL as usize..=Register::R15L as usize).contains(&number) => {
            (number - Register::SPL as usize + 4, 8, 0)
        }
        _ => {
            return Err(TranslateError::new(
                ip,
                "register",
                format!("unsupported_{reg:?}"),
            ));
        }
    };
    Ok(RegPart {
        index,
        width,
        shift,
    })
}

pub fn width(instruction: &Instruction, operand: u32) -> u32 {
    match instruction.op_kind(operand) {
        OpKind::Register => register(instruction.op_register(operand), instruction.ip())
            .map_or(64, |part| part.width),
        OpKind::Memory => instruction.memory_size().size() as u32 * 8,
        OpKind::Immediate8
        | OpKind::Immediate8to16
        | OpKind::Immediate8to32
        | OpKind::Immediate8to64 => 8,
        OpKind::Immediate16 => 16,
        OpKind::Immediate32 | OpKind::Immediate32to64 => 32,
        _ => 64,
    }
}

pub fn immediate(instruction: &Instruction, operand: u32) -> Option<u64> {
    match instruction.op_kind(operand) {
        OpKind::Immediate8 => Some(instruction.immediate8().into()),
        OpKind::Immediate8to16 => Some(instruction.immediate8to16() as u16 as u64),
        OpKind::Immediate8to32 => Some(instruction.immediate8to32() as u32 as u64),
        OpKind::Immediate8to64 => Some(instruction.immediate8to64() as u64),
        OpKind::Immediate16 => Some(instruction.immediate16().into()),
        OpKind::Immediate32 => Some(instruction.immediate32().into()),
        OpKind::Immediate32to64 => Some(instruction.immediate32to64() as u64),
        OpKind::Immediate64 => Some(instruction.immediate64()),
        _ => None,
    }
}

pub fn effective_address(instruction: &Instruction) -> Result<String, TranslateError> {
    let mut terms = Vec::new();
    if instruction.memory_segment() == Register::FS {
        terms.push("c->fs_base".to_owned());
    }
    if instruction.is_ip_rel_memory_operand() {
        terms.push(format!("0x{:x}ull", instruction.ip_rel_memory_address()));
    } else if instruction.memory_base() != Register::None {
        let part = register(instruction.memory_base(), instruction.ip())?;
        terms.push(format!("r{}", part.index));
        if instruction.memory_displacement64() != 0 {
            terms.push(format!("0x{:x}ull", instruction.memory_displacement64()));
        }
    } else {
        terms.push(format!("0x{:x}ull", instruction.memory_displacement64()));
    }
    if instruction.memory_index() != Register::None {
        let part = register(instruction.memory_index(), instruction.ip())?;
        terms.push(format!(
            "r{} * {}ull",
            part.index,
            instruction.memory_index_scale()
        ));
    }
    Ok(format!("({})", terms.join(" + ")))
}
