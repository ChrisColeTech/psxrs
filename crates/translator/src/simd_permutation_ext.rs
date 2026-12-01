use crate::TranslateError;
use crate::lower::{Lowered, write};
use crate::simd_operand::{source, vector_bytes, vector_register};
use iced_x86::{Instruction, OpKind};
pub fn lower(i: &Instruction, name: &str, vex: bool) -> Result<Option<Lowered>, TranslateError> {
    if matches!(
        name,
        "extractf128" | "extracti128" | "insertf128" | "inserti128"
    ) {
        return lane(i, name).map(Some);
    }
    if matches!(name, "permd" | "permps" | "permq" | "permpd") {
        return permute(i, name, vex).map(Some);
    }
    if matches!(name, "permilps" | "permilpd") {
        return permil(i, name, vex).map(Some);
    }
    if matches!(name, "pmovmskb" | "movmskps" | "movmskpd") {
        return movemask(i, name).map(Some);
    }
    Ok(None)
}
fn lane(i: &Instruction, name: &str) -> Result<Lowered, TranslateError> {
    let d = source(i, 0)?;
    let whole = vector_register(i.op1_register(), i.ip())?;
    let lane = i.immediate8() & 1;
    Ok(Lowered::Code(if name.starts_with("insert") {
        let s = source(i, 2)?;
        format!(
            "lx_vec_insert_lane(c,{},{whole},{},{},{lane});",
            d.register, s.register, s.address
        )
    } else {
        format!(
            "lx_vec_extract_lane(c,{},{},{whole},{lane});",
            d.register, d.address
        )
    }))
}
fn permute(i: &Instruction, name: &str, vex: bool) -> Result<Lowered, TranslateError> {
    let d = vector_register(i.op0_register(), i.ip())?;
    let vector = i.op_kind(2) != OpKind::Immediate8;
    let (a, c, imm) = if vector {
        (source(i, 2)?, source(i, 1)?, 0)
    } else {
        (source(i, 1)?, source(i, 1)?, i.immediate8() as u32)
    };
    let n = vector_bytes(i);
    let ew = if name.ends_with('q') || name.ends_with("pd") {
        8
    } else {
        4
    };
    Ok(Lowered::Code(format!(
        "lx_vec_permute(c,{d},{},{},{},{},{n},{ew},{imm},{},{});",
        a.register,
        a.address,
        c.register,
        c.address,
        vector as u8,
        (vex && n == 16) as u8
    )))
}
fn permil(i: &Instruction, name: &str, vex: bool) -> Result<Lowered, TranslateError> {
    let d = vector_register(i.op0_register(), i.ip())?;
    let a = source(i, 1)?;
    let vector = i.op_count() > 2 && i.op_kind(2) != OpKind::Immediate8;
    let c = if vector { source(i, 2)? } else { source(i, 1)? };
    let n = vector_bytes(i);
    let ew = if name.ends_with("pd") { 8 } else { 4 };
    let imm = if vector { 0 } else { i.immediate8() };
    Ok(Lowered::Code(format!(
        "lx_vec_permute_lane(c,{d},{},{},{},{},{n},{ew},{imm},{},{});",
        a.register,
        a.address,
        c.register,
        c.address,
        vector as u8,
        (vex && n == 16) as u8
    )))
}
fn movemask(i: &Instruction, name: &str) -> Result<Lowered, TranslateError> {
    let s = source(i, 1)?;
    let n = if format!("{:?}", i.op1_register()).starts_with("YMM") {
        32
    } else {
        16
    };
    let ew = if name.ends_with("pd") {
        8
    } else if name.ends_with("ps") {
        4
    } else {
        1
    };
    let v = format!("lx_vec_movemask(c,{},{},{n},{ew})", s.register, s.address);
    Ok(Lowered::Code(write(i, 0, &v, 32)?))
}
