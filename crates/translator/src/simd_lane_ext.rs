use iced_x86::Instruction;

use crate::TranslateError;
use crate::lower::{Lowered, read, write};
use crate::simd_operand::{source, vector_bytes, vector_register};

pub fn lower(i: &Instruction, name: &str, vex: bool) -> Result<Option<Lowered>, TranslateError> {
    if let Some((unsign, input, output)) = pack(name) {
        return binary(i, vex, |d, a, b, n, zu| {
            format!(
                "lx_vec_pack(c,{unsign},{d},{},{},{},{},{n},{input},{output},{zu});",
                a.register, a.address, b.register, b.address
            )
        })
        .map(Some);
    }
    if let Some((sign, input, output)) = widen(name) {
        let d = vector_register(i.op0_register(), i.ip())?;
        let s = source(i, 1)?;
        let n = vector_bytes(i);
        return Ok(Some(Lowered::Code(format!(
            "lx_vec_widen(c,{sign},{d},{},{},{n},{input},{output},{});",
            s.register,
            s.address,
            (vex && n == 16) as u8
        ))));
    }
    if name.starts_with("psign") {
        return binary_simple(i, vex, "lx_vec_sign", suffix(name)?).map(Some);
    }
    if name.starts_with("pavg") {
        return binary_simple(i, vex, "lx_vec_avg", suffix(name)?).map(Some);
    }
    if name == "palignr" {
        return align(i, vex).map(Some);
    }
    if name.starts_with("pinsr") {
        return insert(i, name, vex).map(Some);
    }
    if name == "insertps" {
        return insertps(i, vex).map(Some);
    }
    if name.starts_with("pextr") || name == "extractps" {
        return extract(i, name).map(Some);
    }
    if matches!(name, "movntdq" | "movntdqa" | "movntps") {
        let d = source(i, 0)?;
        let s = source(i, 1)?;
        let n = vector_bytes(i);
        return Ok(Some(Lowered::Code(format!(
            "lx_vec_move(c,{},{},{},{},{n},{});",
            d.register,
            d.address,
            s.register,
            s.address,
            (vex && n == 16) as u8
        ))));
    }
    Ok(None)
}

fn binary<F>(i: &Instruction, vex: bool, emit: F) -> Result<Lowered, TranslateError>
where
    F: FnOnce(i32, crate::simd_operand::Source, crate::simd_operand::Source, u32, u8) -> String,
{
    let d = vector_register(i.op0_register(), i.ip())?;
    let (a, b) = if vex {
        (source(i, 1)?, source(i, 2)?)
    } else {
        (source(i, 0)?, source(i, 1)?)
    };
    let n = vector_bytes(i);
    Ok(Lowered::Code(emit(d, a, b, n, (vex && n == 16) as u8)))
}
fn binary_simple(
    i: &Instruction,
    vex: bool,
    helper: &str,
    ew: u32,
) -> Result<Lowered, TranslateError> {
    binary(i, vex, |d, a, b, n, zu| {
        format!(
            "{helper}(c,{d},{},{},{},{},{n},{ew},{zu});",
            a.register, a.address, b.register, b.address
        )
    })
}
fn pack(name: &str) -> Option<(u8, u32, u32)> {
    match name {
        "packsswb" => Some((0, 2, 1)),
        "packssdw" => Some((0, 4, 2)),
        "packuswb" => Some((1, 2, 1)),
        "packusdw" => Some((1, 4, 2)),
        _ => None,
    }
}
fn widen(name: &str) -> Option<(u8, u32, u32)> {
    let sign = name.starts_with("pmovsx") as u8;
    let q = name
        .strip_prefix("pmovsx")
        .or_else(|| name.strip_prefix("pmovzx"))?;
    let mut chars = q.chars();
    let a = width(chars.next()?)?;
    let b = width(chars.next()?)?;
    Some((sign, a, b))
}
fn suffix(name: &str) -> Result<u32, TranslateError> {
    width(name.chars().last().unwrap_or('x'))
        .ok_or_else(|| TranslateError::new(0, "simd_width", name))
}
fn width(c: char) -> Option<u32> {
    match c {
        'b' => Some(1),
        'w' => Some(2),
        'd' => Some(4),
        'q' => Some(8),
        _ => None,
    }
}
fn align(i: &Instruction, vex: bool) -> Result<Lowered, TranslateError> {
    binary(i, vex, |d, a, b, n, zu| {
        format!(
            "lx_vec_align(c,{d},{},{},{},{},{n},{},{zu});",
            a.register,
            a.address,
            b.register,
            b.address,
            i.immediate8()
        )
    })
}
fn insert(i: &Instruction, name: &str, vex: bool) -> Result<Lowered, TranslateError> {
    let d = vector_register(i.op0_register(), i.ip())?;
    let src = if vex { source(i, 1)? } else { source(i, 0)? };
    let value = read(i, if vex { 2 } else { 1 })?;
    let ew = suffix(name)?;
    Ok(Lowered::Code(format!(
        "lx_vec_insert(c,{d},{},{},{value},{ew},{},{});",
        src.register,
        src.address,
        i.immediate8(),
        (vex && vector_bytes(i) == 16) as u8
    )))
}
fn insertps(i: &Instruction, vex: bool) -> Result<Lowered, TranslateError> {
    let d = vector_register(i.op0_register(), i.ip())?;
    let (a, b) = if vex {
        (source(i, 1)?, source(i, 2)?)
    } else {
        (source(i, 0)?, source(i, 1)?)
    };
    Ok(Lowered::Code(format!(
        "lx_insertps(c,{d},{},{},{},{},{},{});",
        a.register,
        a.address,
        b.register,
        b.address,
        i.immediate8(),
        vex as u8
    )))
}
fn extract(i: &Instruction, name: &str) -> Result<Lowered, TranslateError> {
    let s = source(i, 1)?;
    let ew = if name == "extractps" {
        4
    } else {
        suffix(name)?
    };
    let value = format!(
        "lx_vec_extract(c,{},{},{ew},{})",
        s.register,
        s.address,
        i.immediate8()
    );
    Ok(Lowered::Code(write(i, 0, &value, ew * 8)?))
}
