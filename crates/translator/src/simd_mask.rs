use iced_x86::{Instruction, OpKind, Register};

use crate::TranslateError;
use crate::lower::Lowered;
use crate::simd_operand::{source, vector_register};

/// `maskmovdqu xmm1, xmm2` (and its VEX form): each byte of xmm1 whose mask byte in xmm2 has
/// its top bit set is stored at `[rdi + index]`; the other memory bytes are not touched.
fn byte_mask_store(i: &Instruction) -> Result<Lowered, TranslateError> {
    if i.op0_kind() != OpKind::MemorySegRDI || i.segment_prefix() != Register::None {
        return Err(TranslateError::new(
            i.ip(),
            "maskmovdqu",
            "only a 64-bit rdi destination without a segment override is lowered",
        ));
    }
    let value = vector_register(i.op1_register(), i.ip())?;
    let mask = vector_register(i.op2_register(), i.ip())?;
    Ok(Lowered::Code(format!(
        "{{uint8_t s[32],m[32];lx_vec_get(c,{value},0,16,s);lx_vec_get(c,{mask},0,16,m);\
         for(int k=0;k<16;k++)if(m[k]&0x80)lx_store(c,r7+k,1,s[k]);}}"
    )))
}

pub fn lower(i: &Instruction, name: &str, vex: bool) -> Result<Option<Lowered>, TranslateError> {
    if name == "maskmovdqu" {
        return byte_mask_store(i).map(Some);
    }
    if !matches!(name, "maskmovps" | "maskmovpd" | "pmaskmovd" | "pmaskmovq") {
        return Ok(None);
    }
    let store = i.op0_kind() == OpKind::Memory;
    let vector = if store {
        i.op2_register()
    } else {
        i.op0_register()
    };
    let n = if format!("{vector:?}").starts_with("YMM") {
        32
    } else {
        16
    };
    let ew = if name.ends_with("pd") || name.ends_with('q') {
        8
    } else {
        4
    };
    let d = source(i, 0)?;
    let m = source(i, 1)?;
    let s = source(i, 2)?;
    Ok(Some(Lowered::Code(format!(
        "lx_vec_mask_move(c,{},{},{},{},{},{},{},{n},{ew},{});",
        store as u8,
        d.register,
        d.address,
        m.register,
        m.address,
        s.register,
        s.address,
        (vex && n == 16) as u8
    ))))
}
