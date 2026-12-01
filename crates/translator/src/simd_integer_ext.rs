use iced_x86::Instruction;

use crate::TranslateError;
use crate::lower::Lowered;
use crate::simd_operand::{source, vector_bytes, vector_register};

pub fn lower(i: &Instruction, name: &str, vex: bool) -> Result<Option<Lowered>, TranslateError> {
    if matches!(name, "psllvd" | "psllvq" | "psrlvd" | "psrlvq" | "psravd") {
        let op = if name.starts_with("psll") {
            0
        } else if name.starts_with("psrl") {
            1
        } else {
            2
        };
        let d = vector_register(i.op0_register(), i.ip())?;
        let a = source(i, 1)?;
        let b = source(i, 2)?;
        let n = vector_bytes(i);
        let ew = if name.ends_with('q') { 8 } else { 4 };
        return Ok(Some(Lowered::Code(format!(
            "lx_vec_variable_shift(c,{op},{d},{},{},{},{},{n},{ew},{});",
            a.register,
            a.address,
            b.register,
            b.address,
            (vex && n == 16) as u8
        ))));
    }
    if let Some((op, sign, ew)) = operation(name) {
        return binary(i, vex, op, sign, ew).map(Some);
    }
    if let Some(ew) = broadcast_width(name) {
        let d = vector_register(i.op0_register(), i.ip())?;
        let s = source(i, 1)?;
        let n = vector_bytes(i);
        return Ok(Some(Lowered::Code(format!(
            "lx_vec_broadcast(c,{d},{},{},{n},{ew},{});",
            s.register,
            s.address,
            (vex && n == 16) as u8
        ))));
    }
    if matches!(name, "broadcastf128" | "broadcasti128") {
        let d = vector_register(i.op0_register(), i.ip())?;
        let s = source(i, 1)?;
        return Ok(Some(Lowered::Code(format!(
            "lx_vec_broadcast(c,{d},{},{},32,16,0);",
            s.register, s.address
        ))));
    }
    if matches!(name, "phaddd" | "phaddw" | "phsubd" | "phsubw") {
        let d = vector_register(i.op0_register(), i.ip())?;
        let (a, b) = if vex {
            (source(i, 1)?, source(i, 2)?)
        } else {
            (source(i, 0)?, source(i, 1)?)
        };
        let n = vector_bytes(i);
        let ew = if name.ends_with('w') { 2 } else { 4 };
        return Ok(Some(Lowered::Code(format!(
            "lx_vec_horizontal_int(c,{},{d},{},{},{},{},{n},{ew},{});",
            name.starts_with("phsub") as u8,
            a.register,
            a.address,
            b.register,
            b.address,
            (vex && n == 16) as u8
        ))));
    }
    if let Some(op) = special(name) {
        return special_binary(i, vex, op).map(Some);
    }
    Ok(None)
}

fn operation(name: &str) -> Option<(&'static str, bool, u32)> {
    let ew = suffix_width(name)?;
    if name.starts_with("pcmpeq") {
        Some(("LX_IEQ", false, ew))
    } else if name.starts_with("pcmpgt") {
        Some(("LX_IGT", true, ew))
    } else if name.starts_with("pmin") {
        Some(("LX_IMIN", signed_suffix(name), ew))
    } else if name.starts_with("pmax") {
        Some(("LX_IMAX", signed_suffix(name), ew))
    } else if name.starts_with("pmull") {
        Some(("LX_IMULLO", false, ew))
    } else if name.starts_with("pabs") {
        Some(("LX_IABS", true, ew))
    } else {
        None
    }
}

fn binary(
    i: &Instruction,
    vex: bool,
    op: &str,
    sign: bool,
    ew: u32,
) -> Result<Lowered, TranslateError> {
    let d = vector_register(i.op0_register(), i.ip())?;
    let unary = op == "LX_IABS";
    let (a, b) = if unary {
        let a = source(i, 1)?;
        (source(i, 1)?, a)
    } else if vex {
        (source(i, 1)?, source(i, 2)?)
    } else {
        (source(i, 0)?, source(i, 1)?)
    };
    let n = vector_bytes(i);
    Ok(Lowered::Code(format!(
        "lx_vec_integer_ext(c,{op},{},{d},{},{},{},{},{n},{ew},{});",
        sign as u8,
        a.register,
        a.address,
        b.register,
        b.address,
        (vex && n == 16) as u8
    )))
}

fn broadcast_width(name: &str) -> Option<u32> {
    if !name.starts_with("pbroadcast") && !name.starts_with("broadcast") {
        return None;
    }
    // Here `sd` is a double; in the integer names `suffix_width` reads it is a signed dword.
    if name == "broadcastsd" {
        return Some(8);
    }
    suffix_width(name)
}

fn suffix_width(name: &str) -> Option<u32> {
    if name.ends_with('b') {
        Some(1)
    } else if name.ends_with('w') {
        Some(2)
    } else if name.ends_with('d') || name.ends_with("ps") || name.ends_with("ss") {
        Some(4)
    } else if name.ends_with('q') || name.ends_with("sd") || name.ends_with("pd") {
        Some(8)
    } else {
        None
    }
}

fn signed_suffix(name: &str) -> bool {
    name.ends_with("sb") || name.ends_with("sw") || name.ends_with("sd")
}
fn special(name: &str) -> Option<&'static str> {
    match name {
        "pmuldq" => Some("LX_MULDQ"),
        "pmuludq" => Some("LX_MULUDQ"),
        "pmulhw" => Some("LX_MULHW"),
        "pmulhuw" => Some("LX_MULHUW"),
        "pmaddwd" => Some("LX_MADDWD"),
        "pmaddubsw" => Some("LX_MADDUBSW"),
        "psadbw" => Some("LX_SADBW"),
        _ => None,
    }
}
fn special_binary(i: &Instruction, vex: bool, op: &str) -> Result<Lowered, TranslateError> {
    let d = vector_register(i.op0_register(), i.ip())?;
    let (a, b) = if vex {
        (source(i, 1)?, source(i, 2)?)
    } else {
        (source(i, 0)?, source(i, 1)?)
    };
    let n = vector_bytes(i);
    Ok(Lowered::Code(format!(
        "lx_vec_special_int(c,{op},{d},{},{},{},{},{n},{});",
        a.register,
        a.address,
        b.register,
        b.address,
        (vex && n == 16) as u8
    )))
}
