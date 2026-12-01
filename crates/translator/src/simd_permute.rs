use iced_x86::{Instruction, OpKind};

use crate::TranslateError;
use crate::flags::FROM_CPU;
use crate::lower::Lowered;
use crate::simd_operand::{source, vector_bytes, vector_register};

pub fn lower(i: &Instruction, name: &str, vex: bool) -> Result<Option<Lowered>, TranslateError> {
    if name.starts_with("cmp") && matches_suffix(name) {
        return compare(i, name, vex).map(Some);
    }
    if let Some((op, width)) = shuffle_kind(name) {
        return shuffle(i, vex, op, width).map(Some);
    }
    if let Some(lowered) = crate::simd_lane::lower(i, name, vex)? {
        return Ok(Some(lowered));
    }
    if matches!(name, "haddps" | "haddpd" | "hsubps" | "hsubpd") {
        let d = vector_register(i.op0_register(), i.ip())?;
        let (a, b) = if vex {
            (source(i, 1)?, source(i, 2)?)
        } else {
            (source(i, 0)?, source(i, 1)?)
        };
        let n = vector_bytes(i);
        let ew = if name.ends_with("pd") { 8 } else { 4 };
        return Ok(Some(Lowered::Code(format!(
            "lx_vec_horizontal(c,{},{d},{},{},{},{},{n},{ew},{});",
            name.starts_with("hsub") as u8,
            a.register,
            a.address,
            b.register,
            b.address,
            (vex && n == 16) as u8
        ))));
    }
    if name.starts_with("round") {
        let d = vector_register(i.op0_register(), i.ip())?;
        // A scalar form keeps the other lanes of its destination, or of VEX's second operand.
        let three = vex && i.op_count() > 3;
        let merge = vector_register(i.op_register(three as u32), i.ip())?;
        let s = source(i, if three { 2 } else { 1 })?;
        let n = vector_bytes(i);
        let ew = if name.ends_with("pd") || name.ends_with("sd") {
            8
        } else {
            4
        };
        return Ok(Some(Lowered::Code(format!(
            "lx_vec_round(c,{d},{merge},{},{},{n},{ew},{},{},{});",
            s.register,
            s.address,
            (name.ends_with("ss") || name.ends_with("sd")) as u8,
            i.immediate8(),
            (vex && n == 16) as u8
        ))));
    }
    if matches!(name, "ptest" | "testps" | "testpd") {
        let a = source(i, 0)?;
        let b = source(i, 1)?;
        let n = vector_bytes(i);
        let ew = match name {
            "testps" => 4,
            "testpd" => 8,
            _ => 1,
        };
        return Ok(Some(Lowered::Code(format!(
            "lx_vec_test(c,{},{},{},{},{n},{ew});{FROM_CPU}",
            a.register, a.address, b.register, b.address
        ))));
    }
    Ok(None)
}

fn matches_suffix(name: &str) -> bool {
    ["ps", "pd", "ss", "sd"]
        .iter()
        .any(|suffix| name.ends_with(suffix))
}

fn compare(i: &Instruction, name: &str, vex: bool) -> Result<Lowered, TranslateError> {
    let d = vector_register(i.op0_register(), i.ip())?;
    let (a, b, imm_op) = if vex {
        (source(i, 1)?, source(i, 2)?, 3)
    } else {
        (source(i, 0)?, source(i, 1)?, 2)
    };
    let n = vector_bytes(i);
    let ew = if name.ends_with("pd") || name.ends_with("sd") {
        8
    } else {
        4
    };
    let scalar = name.ends_with("ss") || name.ends_with("sd");
    let pred = immediate(i, imm_op);
    Ok(Lowered::Code(format!(
        "lx_vec_compare(c,{d},{},{},{},{},{n},{ew},{},{pred},{});",
        a.register,
        a.address,
        b.register,
        b.address,
        scalar as u8,
        (vex && n == 16) as u8
    )))
}

fn shuffle_kind(name: &str) -> Option<(&'static str, u32)> {
    match name {
        "shufps" => Some(("LX_SHUFPS", 4)),
        "shufpd" => Some(("LX_SHUFPD", 8)),
        "pshufd" => Some(("LX_PSHUFD", 4)),
        "pshuflw" => Some(("LX_PSHUFLW", 2)),
        "pshufhw" => Some(("LX_PSHUFHW", 2)),
        "pshufb" => Some(("LX_PSHUFB", 1)),
        _ if name.starts_with("unpckl") || name.starts_with("punpckl") => {
            Some(("LX_UNPACK_LO", element_width(name)?))
        }
        _ if name.starts_with("unpckh") || name.starts_with("punpckh") => {
            Some(("LX_UNPACK_HI", element_width(name)?))
        }
        _ => None,
    }
}

fn shuffle(i: &Instruction, vex: bool, op: &str, ew: u32) -> Result<Lowered, TranslateError> {
    let d = vector_register(i.op0_register(), i.ip())?;
    let three = vex && i.op_count() >= 3 && i.op_kind(2) != OpKind::Immediate8;
    let (a, b, imm_op) = if three {
        (source(i, 1)?, source(i, 2)?, 3)
    } else {
        // The one-source shuffles (`pshufd`) read operand 1 in both encodings; the two-source
        // legacy ones also read their destination.
        let one_source = op.starts_with("LX_PSHUF") && op != "LX_PSHUFB";
        (source(i, (vex || one_source) as u32)?, source(i, 1)?, 2)
    };
    let n = vector_bytes(i);
    let imm = if i.op_count() > imm_op {
        immediate(i, imm_op)
    } else {
        0
    };
    Ok(Lowered::Code(format!(
        "lx_vec_shuffle(c,{op},{d},{},{},{},{},{n},{ew},{imm},{});",
        a.register,
        a.address,
        b.register,
        b.address,
        (vex && n == 16) as u8
    )))
}

/// The interleaved lane width of an unpack: `bw` bytes, `wd` words, `dq`/`ps` dwords,
/// `qdq`/`pd` qwords. The longer suffixes are tested first: `punpcklqdq` also ends in `dq` and
/// `unpcklpd` in `d` (both were lowered as dword interleaves; Peach Beach Splash's libc built a
/// pointer pair with `vpunpcklqdq` and read `0x415d91a8415d9168`).
fn element_width(name: &str) -> Option<u32> {
    if name.ends_with("qdq") || name.ends_with("pd") {
        Some(8)
    } else if name.ends_with("dq") || name.ends_with("ps") {
        Some(4)
    } else if name.ends_with("wd") {
        Some(2)
    } else if name.ends_with("bw") {
        Some(1)
    } else {
        None
    }
}

fn immediate(i: &Instruction, operand: u32) -> u32 {
    if operand + 1 == i.op_count() {
        i.immediate8() as u32
    } else {
        0
    }
}
