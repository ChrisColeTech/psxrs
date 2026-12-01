use iced_x86::Instruction;

use crate::TranslateError;
use crate::lower::Lowered;
use crate::operand::effective_address;
use crate::simd_operand::{source, vector_bytes, vector_register};

pub fn lower(i: &Instruction) -> Result<Option<Lowered>, TranslateError> {
    if crate::lower_string::is_string(i) {
        return Ok(None);
    }
    let original = format!("{:?}", i.mnemonic()).to_ascii_lowercase();
    let (name, vex) = original
        .strip_prefix('v')
        .map_or((original.as_str(), false), |n| (n, true));
    if matches!(name, "ldmxcsr" | "stmxcsr") {
        let a = effective_address(i)?;
        return Ok(Some(Lowered::Code(if name == "ldmxcsr" {
            format!(
                "lx_mxcsr_leave(c,LX_MXCSR);c->mxcsr=(uint32_t)lx_load(c,{a},4)&0xffffu;LX_MXCSR=lx_mxcsr_enter(c);"
            )
        } else {
            format!(
                "lx_mxcsr_leave(c,LX_MXCSR);lx_store(c,{a},4,c->mxcsr);LX_MXCSR=lx_mxcsr_enter(c);"
            )
        })));
    }
    if matches!(name, "zeroupper" | "zeroall") && vex {
        let s = if name == "zeroupper" { 16 } else { 0 };
        return Ok(Some(Lowered::Code(format!(
            "for(unsigned q=0;q<16;q++)memset(c->ymm[q].bytes+{s},0,{});",
            32 - s
        ))));
    }
    if matches!(name, "extrq" | "insertq") {
        return sse4a(i, name == "insertq").map(Some);
    }
    if matches!(name, "rcpps" | "rcpss" | "rsqrtps" | "rsqrtss") {
        let d = vector_register(i.op0_register(), i.ip())?;
        let s = source(i, if vex && i.op_count() > 2 { 2 } else { 1 })?;
        let n = vector_bytes(i);
        return Ok(Some(Lowered::Code(format!(
            "lx_vec_approx(c,{},{d},{},{},{n},{},{});",
            name.starts_with("rsqrt") as u8,
            s.register,
            s.address,
            name.ends_with("ss") as u8,
            (vex && n == 16) as u8
        ))));
    }
    if matches!(name, "comiss" | "comisd" | "ucomiss" | "ucomisd") {
        let a = source(i, 0)?;
        let b = source(i, 1)?;
        let ew = if name.ends_with("sd") { 8 } else { 4 };
        return Ok(Some(Lowered::Code(format!(
            "lx_fp_compare_flags(c,{},{},{},{},{ew},{});F.old=c->rflags;F.defined=0;",
            a.register,
            a.address,
            b.register,
            b.address,
            name.starts_with('u') as u8
        ))));
    }
    macro_rules! family {
        ($module:ident) => {
            if let Some(q) = crate::$module::lower(i, name, vex)? {
                return Ok(Some(q));
            }
        };
    }
    family!(simd_core);
    family!(simd_integer);
    family!(simd_integer_ext);
    family!(simd_lane_ext);
    family!(simd_mask);
    family!(simd_move_ext);
    family!(simd_permute);
    family!(simd_permutation_ext);
    family!(simd_convert);
    family!(simd_remaining);
    family!(simd_crypto);
    Ok(None)
}

fn sse4a(i: &Instruction, insert: bool) -> Result<Lowered, TranslateError> {
    let d = vector_register(i.op0_register(), i.ip())?;
    let s = if insert {
        vector_register(i.op1_register(), i.ip())?
    } else {
        0
    };
    if i.op_count() > 2 {
        let l = i.immediate8();
        let x = i.immediate8_2nd();
        return Ok(Lowered::Code(if insert {
            format!("lx_insertq(c,{d},{s},{l},{x});")
        } else {
            format!("lx_extrq(c,{d},{l},{x});")
        }));
    }
    let q = vector_register(i.op1_register(), i.ip())?;
    Ok(Lowered::Code(if insert {
        format!("lx_insertq(c,{d},{s},c->ymm[{s}].bytes[8],c->ymm[{s}].bytes[9]);")
    } else {
        format!("lx_extrq(c,{d},c->ymm[{q}].bytes[0],c->ymm[{q}].bytes[1]);")
    }))
}
