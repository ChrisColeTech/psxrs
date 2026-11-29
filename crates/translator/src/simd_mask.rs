use iced_x86::{Instruction, OpKind};

use crate::TranslateError;
use crate::lower::Lowered;
use crate::simd_operand::source;

pub fn lower(i: &Instruction, name: &str, vex: bool) -> Result<Option<Lowered>, TranslateError> {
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
