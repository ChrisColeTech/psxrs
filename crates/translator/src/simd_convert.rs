use iced_x86::{Instruction, OpKind};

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
    let three = vex && scalar;
    // A scalar form keeps the other lanes of its destination, or of VEX's second operand, which
    // the helper reads before it writes: the destination may be the source.
    let merge = vector_register(i.op_register(three as u32), i.ip())?;
    let s = source(i, if three { 2 } else { 1 })?;
    let n = vector_bytes(i);
    let (sn, dn) = if scalar {
        (if name.ends_with("2sd") { 4 } else { 8 }, 16)
    } else {
        widths(i, name, n)
    };
    Ok(Some(Lowered::Code(format!(
        "lx_vec_cvt(c,{op},{d},{merge},{},{},{sn},{dn},{},{},{});",
        s.register,
        s.address,
        name.contains("cvtt") as u8,
        scalar as u8,
        (vex && n == 16) as u8
    ))))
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

/// The bytes a packed conversion reads and writes; `n` is its destination's width. A narrowing
/// one writes a whole XMM register, zeroing what it does not fill, and its source may be a YMM.
fn widths(i: &Instruction, name: &str, n: u32) -> (u32, u32) {
    if name.contains("ps2pd") || name.contains("dq2pd") {
        (n / 2, n)
    } else if name.contains("pd2ps") || name.contains("pd2dq") {
        let source = match i.op1_kind() {
            OpKind::Register => i.op1_register().size(),
            _ => i.memory_size().size(),
        };
        (source as u32, n)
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
    // The alternating forms start like the plain ones.
    let tag = if name.starts_with("fmaddsub") {
        "fmaddsub"
    } else if name.starts_with("fmsubadd") {
        "fmsubadd"
    } else if name.starts_with("fnmadd") {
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
