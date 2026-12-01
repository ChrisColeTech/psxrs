use crate::TranslateError;
use crate::lower::Lowered;
use crate::simd_operand::{source, vector_bytes, vector_register};
use iced_x86::{Instruction, OpKind};
pub fn lower(i: &Instruction, name: &str, vex: bool) -> Result<Option<Lowered>, TranslateError> {
    if matches!(name, "movddup" | "movshdup" | "movsldup") {
        let d = vector_register(i.op0_register(), i.ip())?;
        let s = source(i, 1)?;
        let n = vector_bytes(i);
        let op = if name == "movddup" {
            0
        } else if name == "movshdup" {
            1
        } else {
            2
        };
        return Ok(Some(Lowered::Code(format!(
            "lx_vec_dup(c,{op},{d},{},{},{n},{});",
            s.register,
            s.address,
            (vex && n == 16) as u8
        ))));
    }
    if !matches!(
        name,
        "movhpd" | "movhps" | "movlpd" | "movlps" | "movhlps" | "movlhps"
    ) {
        return Ok(None);
    }
    if i.op0_kind() == OpKind::Memory {
        let d = source(i, 0)?;
        let s = vector_register(i.op1_register(), i.ip())?;
        let high = name.starts_with("movh") as u8;
        return Ok(Some(Lowered::Code(format!(
            "lx_vec_put(c,{},{},8,c->ymm[{s}].bytes+{high}*8);",
            d.register, d.address
        ))));
    }
    let d = vector_register(i.op0_register(), i.ip())?;
    let (a, b) = if vex && i.op_count() > 2 {
        (source(i, 1)?, source(i, 2)?)
    } else {
        (source(i, 0)?, source(i, 1)?)
    };
    let op = if name == "movhlps" {
        3
    } else if name == "movlhps" {
        2
    } else if name.contains("movh") {
        1
    } else {
        0
    };
    Ok(Some(Lowered::Code(format!(
        "lx_vec_partial(c,{op},{d},{},{},{},{},8,{});",
        a.register, a.address, b.register, b.address, vex as u8
    ))))
}
