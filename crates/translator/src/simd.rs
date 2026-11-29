use iced_x86::{Instruction, OpKind};

use crate::TranslateError;
use crate::lower::Lowered;
use crate::operand::effective_address;
use crate::simd_operand::{source, vector_bytes, vector_register};

pub fn lower(instruction: &Instruction) -> Result<Option<Lowered>, TranslateError> {
    let original = format!("{:?}", instruction.mnemonic()).to_ascii_lowercase();
    let (name, vex) = original
        .strip_prefix('v')
        .map_or((original.as_str(), false), |name| (name, true));
    if matches!(name, "ldmxcsr" | "stmxcsr") {
        let address = effective_address(instruction)?;
        let code = if name == "ldmxcsr" {
            format!("c->mxcsr=(uint32_t)lx_load(c,{address},4)&0xffffu;")
        } else {
            format!("lx_store(c,{address},4,c->mxcsr);")
        };
        return Ok(Some(Lowered::Code(code)));
    }
    if matches!(name, "zeroupper" | "zeroall") && vex {
        let start = if name == "zeroupper" { 16 } else { 0 };
        return Ok(Some(Lowered::Code(format!(
            "for(unsigned q=0;q<16;q++)memset(c->ymm[q].bytes+{start},0,{});",
            32 - start
        ))));
    }
    if name == "extrq" {
        return sse4a(instruction, false).map(Some);
    }
    if name == "insertq" {
        return sse4a(instruction, true).map(Some);
    }
    if is_move(name) {
        return move_instruction(instruction, name, vex).map(Some);
    }
    if let Some(op) = fp_operation(name) {
        return fp_instruction(instruction, name, vex, op).map(Some);
    }
    if let Some(op) = logic_operation(name) {
        return logic_instruction(instruction, vex, op).map(Some);
    }
    if let Some(lowered) = crate::simd_integer::lower(instruction, name, vex)? {
        return Ok(Some(lowered));
    }
    Ok(None)
}

fn sse4a(i: &Instruction, insert: bool) -> Result<Lowered, TranslateError> {
    let destination = vector_register(i.op0_register(), i.ip())?;
    let source = if insert {
        vector_register(i.op1_register(), i.ip())?
    } else {
        0
    };
    let (length, index) = if i.op_count() > 2 {
        (i.immediate8() as u32, i.immediate8_2nd() as u32)
    } else {
        let control = vector_register(i.op1_register(), i.ip())?;
        return Ok(Lowered::Code(if insert {
            format!(
                "lx_insertq(c,{destination},{source},c->ymm[{source}].bytes[8],c->ymm[{source}].bytes[9]);"
            )
        } else {
            format!(
                "lx_extrq(c,{destination},c->ymm[{control}].bytes[0],c->ymm[{control}].bytes[1]);"
            )
        }));
    };
    Ok(Lowered::Code(if insert {
        format!("lx_insertq(c,{destination},{source},{length},{index});")
    } else {
        format!("lx_extrq(c,{destination},{length},{index});")
    }))
}

fn is_move(name: &str) -> bool {
    matches!(
        name,
        "movaps"
            | "movups"
            | "movapd"
            | "movupd"
            | "movdqa"
            | "movdqu"
            | "movss"
            | "movsd"
            | "movd"
            | "movq"
    )
}

fn move_instruction(i: &Instruction, name: &str, vex: bool) -> Result<Lowered, TranslateError> {
    let destination = source(i, 0)?;
    let value = source(i, 1)?;
    let size = match name {
        "movss" | "movd" => 4,
        "movsd" | "movq" => 8,
        _ => vector_bytes(i),
    };
    let zero = i.op0_kind() == OpKind::Register && vex && size <= 16;
    Ok(Lowered::Code(format!(
        "lx_vec_move(c,{},{},{},{},{size},{});",
        destination.register, destination.address, value.register, value.address, zero as u8
    )))
}

fn fp_operation(name: &str) -> Option<&'static str> {
    let family = ["ps", "pd", "ss", "sd"]
        .into_iter()
        .find_map(|suffix| name.strip_suffix(suffix));
    if family == Some("add") {
        Some("LX_VADD")
    } else if family == Some("sub") {
        Some("LX_VSUB")
    } else if family == Some("mul") {
        Some("LX_VMUL")
    } else if family == Some("div") {
        Some("LX_VDIV")
    } else if family == Some("min") {
        Some("LX_VMIN")
    } else if family == Some("max") {
        Some("LX_VMAX")
    } else if family == Some("sqrt") {
        Some("LX_VSQRT")
    } else {
        None
    }
}

fn fp_instruction(
    i: &Instruction,
    name: &str,
    vex: bool,
    op: &str,
) -> Result<Lowered, TranslateError> {
    let destination = vector_register(i.op0_register(), i.ip())?;
    let unary = name.starts_with("sqrt");
    let (left, right) = if unary {
        let value = source(i, 1)?;
        (source(i, 1)?, value)
    } else if vex {
        (source(i, 1)?, source(i, 2)?)
    } else {
        (source(i, 0)?, source(i, 1)?)
    };
    let bytes = vector_bytes(i);
    let scalar = name.ends_with("ss") || name.ends_with("sd");
    let width = if name.ends_with("pd") || name.ends_with("sd") {
        8
    } else {
        4
    };
    Ok(Lowered::Code(format!(
        "lx_vec_fp(c,{op},{destination},{},{},{},{},{bytes},{width},{},{});",
        left.register,
        left.address,
        right.register,
        right.address,
        scalar as u8,
        (vex && bytes == 16) as u8
    )))
}

fn logic_operation(name: &str) -> Option<&'static str> {
    match name {
        "andps" | "andpd" | "pand" => Some("LX_VAND"),
        "andnps" | "andnpd" | "pandn" => Some("LX_VANDN"),
        "orps" | "orpd" | "por" => Some("LX_VOR"),
        "xorps" | "xorpd" | "pxor" => Some("LX_VXOR"),
        _ => None,
    }
}

fn logic_instruction(i: &Instruction, vex: bool, op: &str) -> Result<Lowered, TranslateError> {
    let destination = vector_register(i.op0_register(), i.ip())?;
    let (left, right) = if vex {
        (source(i, 1)?, source(i, 2)?)
    } else {
        (source(i, 0)?, source(i, 1)?)
    };
    let bytes = vector_bytes(i);
    Ok(Lowered::Code(format!(
        "lx_vec_logic(c,{op},{destination},{},{},{},{},{bytes},{});",
        left.register,
        left.address,
        right.register,
        right.address,
        (vex && bytes == 16) as u8
    )))
}
