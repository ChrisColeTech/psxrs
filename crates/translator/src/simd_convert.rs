use iced_x86::Instruction;

use crate::TranslateError;
use crate::lower::Lowered;
use crate::simd_operand::{source, vector_bytes, vector_register};

pub fn lower(i: &Instruction, name: &str, vex: bool) -> Result<Option<Lowered>, TranslateError> {
    if name.starts_with("fmadd")
        || name.starts_with("fmsub")
        || name.starts_with("fnmadd")
        || name.starts_with("fnmsub")
    {
        return fma(i, name).map(Some);
    }
    if name == "cvtph2ps" {
        let d = vector_register(i.op0_register(), i.ip())?;
        let s = source(i, 1)?;
        let n = vector_bytes(i);
        return Ok(Some(Lowered::Code(format!(
            "lx_f16_to_f32(c,{d},{},{},{n},{});",
            s.register,
            s.address,
            (vex && n == 16) as u8
        ))));
    }
    if name == "cvtps2ph" {
        let d = source(i, 0)?;
        let s = source(i, 1)?;
        let n = if format!("{:?}", i.op1_register()).starts_with("YMM") {
            32
        } else {
            16
        };
        let mode = i.immediate8() & 7;
        return Ok(Some(Lowered::Code(format!(
            "lx_f32_to_f16(c,{},{},{},{},{n},{mode});",
            d.register, d.address, s.register, s.address
        ))));
    }
    if matches!(name, "cvtsi2ss" | "cvtsi2sd") {
        return int_to_float(i, name, vex).map(Some);
    }
    if matches!(name, "cvtss2si" | "cvtsd2si" | "cvttss2si" | "cvttsd2si") {
        return float_to_int(i, name).map(Some);
    }
    let Some(op) = operation(name) else {
        return Ok(None);
    };
    let d = vector_register(i.op0_register(), i.ip())?;
    let scalar = name.ends_with("ss") || name.ends_with("sd");
    let source_op = if vex && scalar { 2 } else { 1 };
    if vex && scalar {
        let upper = source(i, 1)?;
        let n = vector_bytes(i);
        let copy = format!(
            "lx_vec_move(c,{d},0,{},{},{n},1);",
            upper.register, upper.address
        );
        let code = conversion(i, name, op, d, source_op, n, scalar, vex)?;
        return Ok(Some(Lowered::Code(format!("{copy}{code}"))));
    }
    let n = vector_bytes(i);
    conversion(i, name, op, d, source_op, n, scalar, vex).map(|code| Some(Lowered::Code(code)))
}

fn int_to_float(i: &Instruction, name: &str, vex: bool) -> Result<Lowered, TranslateError> {
    let d = vector_register(i.op0_register(), i.ip())?;
    let source_op = if vex { 2 } else { 1 };
    let value = crate::lower::read(i, source_op)?;
    let width = crate::operand::width(i, source_op);
    let ew = if name.ends_with("sd") { 8 } else { 4 };
    let copy = if vex {
        let upper = source(i, 1)?;
        format!(
            "lx_vec_move(c,{d},0,{},{},16,1);",
            upper.register, upper.address
        )
    } else {
        String::new()
    };
    let ty = if ew == 8 { "double" } else { "float" };
    Ok(Lowered::Code(format!(
        "{copy}{{{ty} q=({ty})(int64_t)lx_sx({value},{width});memcpy(c->ymm[{d}].bytes,&q,{ew});}}"
    )))
}

fn float_to_int(i: &Instruction, name: &str) -> Result<Lowered, TranslateError> {
    let s = source(i, 1)?;
    let ew = if name.contains("sd") { 8 } else { 4 };
    let width = crate::operand::width(i, 0);
    let value = format!(
        "lx_vec_to_int(c,{},{},{ew},{},{width})",
        s.register,
        s.address,
        name.contains("cvtt") as u8
    );
    Ok(Lowered::Code(crate::lower::write(i, 0, &value, width)?))
}

fn operation(name: &str) -> Option<&'static str> {
    match name {
        "cvtdq2ps" => Some("LX_I32_F32"),
        "cvtdq2pd" => Some("LX_I32_F64"),
        "cvtps2dq" | "cvttps2dq" => Some("LX_F32_I32"),
        "cvtpd2dq" | "cvttpd2dq" => Some("LX_F64_I32"),
        "cvtps2pd" | "cvtss2sd" => Some("LX_F32_F64"),
        "cvtpd2ps" | "cvtsd2ss" => Some("LX_F64_F32"),
        _ => None,
    }
}

#[allow(clippy::too_many_arguments)]
fn conversion(
    i: &Instruction,
    name: &str,
    op: &str,
    d: i32,
    source_op: u32,
    n: u32,
    scalar: bool,
    vex: bool,
) -> Result<String, TranslateError> {
    let s = source(i, source_op)?;
    let (sn, dn) = widths(name, n);
    Ok(format!(
        "lx_vec_cvt(c,{op},{d},{},{},{sn},{dn},{},{},{});",
        s.register,
        s.address,
        name.contains("cvtt") as u8,
        scalar as u8,
        (vex && n == 16) as u8
    ))
}

fn widths(name: &str, n: u32) -> (u32, u32) {
    if name.contains("ps2pd") {
        (n / 2, n)
    } else if name.contains("pd2ps") {
        (n, n / 2)
    } else if name.contains("dq2pd") {
        (n / 2, n)
    } else if name.contains("pd2dq") {
        (n, n / 2)
    } else {
        (n, n)
    }
}

fn fma(i: &Instruction, name: &str) -> Result<Lowered, TranslateError> {
    let d = vector_register(i.op0_register(), i.ip())?;
    let b = source(i, 1)?;
    let c = source(i, 2)?;
    let form = if name.contains("132") {
        132
    } else if name.contains("213") {
        213
    } else {
        231
    };
    let n = vector_bytes(i);
    let suffix = if name.ends_with("pd") {
        "pd"
    } else if name.ends_with("sd") {
        "sd"
    } else if name.ends_with("ss") {
        "ss"
    } else {
        "ps"
    };
    let tag = if name.starts_with("fnmadd") {
        "fnmadd"
    } else if name.starts_with("fnmsub") {
        "fnmsub"
    } else if name.starts_with("fmsub") {
        "fmsub"
    } else {
        "fmadd"
    };
    let helper = if matches!(suffix, "ss" | "sd") {
        format!("lx_{tag}{form}_{suffix}")
    } else {
        format!("lx_{tag}{form}_{suffix}{}", if n == 32 { 256 } else { 128 })
    };
    Ok(Lowered::Code(format!(
        "{helper}(c,{d},{},{},{},{});",
        b.register, b.address, c.register, c.address
    )))
}
