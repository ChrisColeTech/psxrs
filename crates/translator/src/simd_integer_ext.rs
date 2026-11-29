use iced_x86::{Instruction, OpKind};

use crate::TranslateError;
use crate::lower::Lowered;
use crate::simd_operand::{source, vector_bytes, vector_register};

pub fn lower(i: &Instruction, name: &str, vex: bool) -> Result<Option<Lowered>, TranslateError> {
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
    if matches!(
        name,
        "extractf128" | "extracti128" | "insertf128" | "inserti128"
    ) {
        return lane(i, name).map(Some);
    }
    if matches!(name, "permd" | "permps" | "permq" | "permpd") {
        return permute(i, name, vex).map(Some);
    }
    if matches!(name, "pmovmskb" | "movmskps" | "movmskpd") {
        return movemask(i, name).map(Some);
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

fn lane(i: &Instruction, name: &str) -> Result<Lowered, TranslateError> {
    let insert = name.starts_with("insert");
    let (d, s) = if insert {
        (source(i, 0)?, source(i, 2)?)
    } else {
        (source(i, 0)?, source(i, 1)?)
    };
    Ok(Lowered::Code(format!(
        "lx_vec_lane(c,{},{},{},{},{},{},{});",
        insert as u8,
        d.register,
        d.address,
        s.register,
        s.address,
        i.immediate8() & 1,
        name.contains('i') as u8
    )))
}

fn permute(i: &Instruction, name: &str, vex: bool) -> Result<Lowered, TranslateError> {
    let d = vector_register(i.op0_register(), i.ip())?;
    let vector_control = i.op_kind(2) != OpKind::Immediate8;
    let (a, control, imm) = if vector_control {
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
        control.register,
        control.address,
        vector_control as u8,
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
    let value = format!("lx_vec_movemask(c,{},{},{n},{ew})", s.register, s.address);
    Ok(Lowered::Code(crate::lower::write(i, 0, &value, 32)?))
}

fn broadcast_width(name: &str) -> Option<u32> {
    if !name.starts_with("pbroadcast") && !name.starts_with("broadcast") {
        return None;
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
