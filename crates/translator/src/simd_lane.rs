use crate::operand::effective_address;
use crate::simd_operand::{source, vector_bytes, vector_register};
use crate::{TranslateError, lower::Lowered};
use iced_x86::{Instruction, OpKind};

pub fn lower(i: &Instruction, name: &str, vex: bool) -> Result<Option<Lowered>, TranslateError> {
    if name.contains("blend") {
        return blend(i, name, vex).map(Some);
    }
    let op = if name.starts_with("psll") {
        0
    } else if name.starts_with("psrl") {
        1
    } else if name.starts_with("psra") {
        2
    } else {
        return Ok(None);
    };
    shift(i, name, vex, op).map(Some)
}
fn blend(i: &Instruction, name: &str, vex: bool) -> Result<Lowered, TranslateError> {
    let d = vector_register(i.op0_register(), i.ip())?;
    let variable = name.contains("blendv");
    let (a, b) = if vex {
        (source(i, 1)?, source(i, 2)?)
    } else {
        (source(i, 0)?, source(i, 1)?)
    };
    let mask = if variable {
        if vex {
            vector_register(i.op3_register(), i.ip())? as u32
        } else {
            0
        }
    } else {
        i.immediate8() as u32
    };
    let n = vector_bytes(i);
    let ew = if name.ends_with("pd") {
        8
    } else if name.ends_with('w') {
        2
    } else if name.ends_with('b') {
        1
    } else {
        4
    };
    Ok(Lowered::Code(format!(
        "lx_vec_blend(c,{d},{},{},{},{},{n},{ew},{mask},{},{});",
        a.register,
        a.address,
        b.register,
        b.address,
        variable as u8,
        (vex && n == 16) as u8
    )))
}
fn shift(i: &Instruction, name: &str, vex: bool, op: u32) -> Result<Lowered, TranslateError> {
    let d = vector_register(i.op0_register(), i.ip())?;
    let a = source(i, if vex { 1 } else { 0 })?;
    let count_op = if vex { 2 } else { 1 };
    let count = if i.op_kind(count_op) == OpKind::Immediate8 {
        i.immediate8().to_string()
    } else if i.op_kind(count_op) == OpKind::Memory {
        format!("lx_shift_count(lx_load(c,{},8))", effective_address(i)?)
    } else {
        format!(
            "lx_shift_count(lx_low_qword(c,{}))",
            vector_register(i.op_register(count_op), i.ip())?
        )
    };
    let n = vector_bytes(i);
    let bytes = name.ends_with("dq");
    let ew = if bytes {
        1
    } else if name.ends_with('w') {
        2
    } else if name.ends_with('q') {
        8
    } else {
        4
    };
    Ok(Lowered::Code(format!(
        "lx_vec_shift(c,{op},{d},{},{},{n},{ew},{count},{},{});",
        a.register,
        a.address,
        bytes as u8,
        (vex && n == 16) as u8
    )))
}
