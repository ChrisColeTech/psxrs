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
    let digits = name
        .strip_prefix("XMM")
        .or_else(|| name.strip_prefix("YMM"))
        .or_else(|| name.strip_prefix("MM"))
        .ok_or_else(|| TranslateError::new(ip, "simd_register", name.clone()))?;
    digits
        .parse()
        .map_err(|_| TranslateError::new(ip, "simd_register", name))
}

pub fn vector_bytes(i: &Instruction) -> u32 {
    if format!("{:?}", i.op0_register()).starts_with("YMM") {
        32
    } else {
        16
    }
}
