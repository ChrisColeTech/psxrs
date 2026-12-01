use iced_x86::{Instruction, OpKind, Register};

use crate::TranslateError;
use crate::operand::effective_address;

pub struct Source {
    pub register: i32,
    pub address: String,
}

pub fn source(i: &Instruction, operand: u32) -> Result<Source, TranslateError> {
    match i.op_kind(operand) {
        OpKind::Register => Ok(Source {
            register: vector_register(i.op_register(operand), i.ip())?,
            address: "0".into(),
        }),
        OpKind::Memory => Ok(Source {
            register: -1,
            address: effective_address(i)?,
        }),
        _ => Err(TranslateError::new(
            i.ip(),
            "simd_operand",
            "unsupported operand",
        )),
    }
}

pub fn vector_register(register: Register, ip: u64) -> Result<i32, TranslateError> {
    let name = format!("{register:?}");
    let (digits, offset) = if let Some(digits) = name.strip_prefix("XMM") {
        (digits, 0)
    } else if let Some(digits) = name.strip_prefix("YMM") {
        (digits, 0)
    } else if let Some(digits) = name.strip_prefix("MM") {
        (digits, 16)
    } else {
        return Err(TranslateError::new(ip, "simd_register", name));
    };
    digits
        .parse()
        .map(|index: i32| index + offset)
        .map_err(|_| TranslateError::new(ip, "simd_register", name))
}

/// The bytes a vector instruction moves: its destination register's width, or, for a store
/// (a memory destination), its source register's.
pub fn vector_bytes(i: &Instruction) -> u32 {
    let register = if i.op0_kind() == OpKind::Memory {
        i.op1_register()
    } else {
        i.op0_register()
    };
    let name = format!("{register:?}");
    if name.starts_with("YMM") {
        32
    } else if name.starts_with("MM") {
        8
    } else {
        16
    }
}
