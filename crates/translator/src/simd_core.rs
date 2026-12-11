use iced_x86::{Instruction, OpKind};

use crate::TranslateError;
use crate::lower::Lowered;
use crate::simd_operand::{source, vector_bytes, vector_register};

pub fn lower(i: &Instruction, name: &str, vex: bool) -> Result<Option<Lowered>, TranslateError> {
    if is_move(name) {
        return move_instruction(i, name, vex).map(Some);
    }
    if let Some(op) = fp_operation(name) {
        return fp_instruction(i, name, vex, op).map(Some);
    }
    if let Some(op) = logic_operation(name) {
        return logic_instruction(i, vex, op).map(Some);
    }
    Ok(None)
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
    let dst_name = format!("{:?}", i.op0_register());
    let src_name = format!("{:?}", i.op1_register());
    let dst_vector = dst_name.starts_with("XMM") || dst_name.starts_with("MM");
    let src_vector = src_name.starts_with("XMM") || src_name.starts_with("MM");
    if dst_vector && i.op1_kind() == OpKind::Register && !src_vector {
        let d = vector_register(i.op0_register(), i.ip())?;
        let value = crate::lower::read(i, 1)?;
        let size = if name == "movd" { 4 } else { 8 };
        // The rest of the 128-bit register is zeroed, with or without VEX.
        return Ok(Lowered::Code(format!(
            "lx_vec_from_u64(c,{d},{value},{size},{});lx_vec_clear_from(c,{d},{size});",
            vex as u8
        )));
    }
    if src_vector && i.op0_kind() == OpKind::Register && !dst_vector {
        let s = vector_register(i.op1_register(), i.ip())?;
        let size = if name == "movd" { 32 } else { 64 };
        return Ok(Lowered::Code(crate::lower::write(
            i,
            0,
            &format!("lx_vec_u64(c,{s})"),
            size,
        )?));
    }
    if i.op_count() == 3 {
        return scalar_merge(i, if name == "movss" { 4 } else { 8 });
    }
    let destination = source(i, 0)?;
    let value = source(i, 1)?;
    let size = match name {
        "movss" | "movd" => 4,
        "movsd" | "movq" => 8,
        _ => vector_bytes(i),
    };
    let to_register = i.op0_kind() == OpKind::Register;
    let zero = to_register && vex && size <= 16;
    let mut code = format!(
        "lx_vec_move(c,{},{},{},{},{size},{});",
        destination.register, destination.address, value.register, value.address, zero as u8
    );
    // A scalar loaded from memory, and `movq` between registers, zero the rest of the 128-bit
    // register; `movss` and `movsd` between registers keep it.
    let scalar = matches!(name, "movss" | "movsd" | "movd" | "movq");
    if scalar && to_register && (i.op1_kind() == OpKind::Memory || name == "movq") {
        code += &format!("lx_vec_clear_from(c,{},{size});", destination.register);
    }
    Ok(Lowered::Code(code))
}

/// `vmovss`/`vmovsd` between registers: the scalar comes from the third operand, the rest of the
/// low 128 bits from the second, and the upper half is zeroed. The scalar is read first because
/// the destination may be either source.
fn scalar_merge(i: &Instruction, size: u32) -> Result<Lowered, TranslateError> {
    let d = vector_register(i.op0_register(), i.ip())?;
    let rest = vector_register(i.op1_register(), i.ip())?;
    let scalar = vector_register(i.op2_register(), i.ip())?;
    Ok(Lowered::Code(format!(
        "{{uint64_t v=lx_vec_u64(c,{scalar});lx_vec_move(c,{d},0,{rest},0,16,1);lx_vec_from_u64(c,{d},v,{size},1);}}"
    )))
}

fn fp_operation(name: &str) -> Option<&'static str> {
    let family = ["ps", "pd", "ss", "sd"]
        .into_iter()
        .find_map(|suffix| name.strip_suffix(suffix));
    if family == Some("add") {
        Some("add")
    } else if family == Some("sub") {
        Some("sub")
    } else if family == Some("mul") {
        Some("mul")
    } else if family == Some("div") {
        Some("div")
    } else if family == Some("min") {
        Some("min")
    } else if family == Some("max") {
        Some("max")
    } else if family == Some("sqrt") {
        Some("sqrt")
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
    let scalar = name.ends_with("ss") || name.ends_with("sd");
    let (left, right) = if unary && scalar && vex && i.op_count() > 2 {
        (source(i, 1)?, source(i, 2)?)
    } else if unary && scalar {
        (source(i, 0)?, source(i, 1)?)
    } else if unary {
        let value = source(i, 1)?;
        (source(i, 1)?, value)
    } else if vex {
        (source(i, 1)?, source(i, 2)?)
    } else {
        (source(i, 0)?, source(i, 1)?)
    };
    let bytes = vector_bytes(i);
    let suffix = if name.ends_with("pd") || name.ends_with("sd") {
        if scalar { "sd" } else { "pd" }
    } else {
        if scalar { "ss" } else { "ps" }
    };
    // Scalar float32 add/sub/mul/div try the inline fast path first (`c_arm64_fp.rs` `LX_SS`).
    let inline = suffix == "ss" && matches!(op, "add" | "sub" | "mul" | "div");
    let helper = if inline {
        format!("LX_SS({op},LX_V{},c,", op.to_uppercase())
    } else if suffix == "ps" && bytes == 16 && matches!(op, "add" | "sub" | "mul" | "div") {
        // Packed float32 of 16 bytes likewise (`LX_PS`).
        format!("LX_PS({op},LX_V{},c,", op.to_uppercase())
    } else if scalar {
        format!("lx_{op}_{suffix}(c,")
    } else {
        format!("lx_{op}_{suffix}{}(c,", if bytes == 32 { 256 } else { 128 })
    };
    Ok(Lowered::Code(format!(
        "{helper}{destination},{},{},{},{},{});",
        left.register,
        left.address,
        right.register,
        right.address,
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
