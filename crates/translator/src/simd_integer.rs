use iced_x86::Instruction;

use crate::TranslateError;
use crate::lower::Lowered;
use crate::simd_operand::{source, vector_bytes, vector_register};

pub fn lower(i: &Instruction, name: &str, vex: bool) -> Result<Option<Lowered>, TranslateError> {
    let Some((sub, width)) = operation(name) else {
        return Ok(None);
    };
    let destination = vector_register(i.op0_register(), i.ip())?;
    let (left, right) = if vex {
        (source(i, 1)?, source(i, 2)?)
    } else {
        (source(i, 0)?, source(i, 1)?)
    };
    let bytes = vector_bytes(i);
    Ok(Some(Lowered::Code(format!(
        "lx_vec_int(c,{},{destination},{},{},{},{},{bytes},{width},{});",
        sub as u8,
        left.register,
        left.address,
        right.register,
        right.address,
        (vex && bytes == 16) as u8
    ))))
}

fn operation(name: &str) -> Option<(bool, u32)> {
    let (sub, suffix) = if let Some(suffix) = name.strip_prefix("padd") {
        (false, suffix)
    } else {
        (true, name.strip_prefix("psub")?)
    };
    Some((
        sub,
        match suffix {
            "b" => 1,
            "w" => 2,
            "d" => 4,
            "q" => 8,
            _ => return None,
        },
    ))
}
