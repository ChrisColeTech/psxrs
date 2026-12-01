//! Operands for a form, from iced's description of its opcode.

use iced_x86::{Code, Encoder, Instruction, OpCodeOperandKind as Kind, OpKind, Register};

/// One choice of registers: `pool[n]` is operand n's register number, `base` the register that
/// points at a memory operand, and `high` selects AH, CH, DH and BH for byte registers.
#[derive(Clone, Copy)]
pub struct Choice {
    pub name: &'static str,
    pub pool: [u32; 5],
    pub base: u32,
    pub high: bool,
}

const fn choice(name: &'static str, pool: [u32; 5], base: u32, high: bool) -> Choice {
    Choice {
        name,
        pool,
        base,
        high,
    }
}

/// Distinct registers; then the first equal to the second, and to the third; the second equal to
/// the third; the registers instructions use implicitly; the high byte registers; a memory base
/// that is also the first register, and rsp as the base.
pub const CHOICES: [Choice; 8] = [
    choice("plain", [3, 9, 10, 11, 8], 14, false),
    choice("a=b", [3, 3, 10, 11, 8], 14, false),
    choice("a=c", [3, 9, 3, 11, 8], 14, false),
    choice("b=c", [3, 9, 9, 11, 8], 14, false),
    choice("implicit", [0, 1, 2, 3, 8], 14, false),
    choice("high", [0, 1, 2, 3, 3], 6, true),
    choice("base=reg", [3, 3, 10, 11, 8], 3, false),
    choice("base=rsp", [3, 9, 10, 11, 8], 4, false),
];

fn byte_register(number: u32, high: bool) -> Register {
    match (number, high) {
        (0..4, true) => Register::AH + number,
        (0..4, false) => Register::AL + number,
        (4..8, _) => Register::SPL + (number - 4),
        _ => Register::R8L + (number - 8),
    }
}

fn register(kind: Kind, number: u32, high: bool) -> Option<Register> {
    let name = format!("{kind:?}");
    let fixed = match kind {
        Kind::al => Some(Register::AL),
        Kind::cl => Some(Register::CL),
        Kind::ax => Some(Register::AX),
        Kind::dx => Some(Register::DX),
        Kind::eax => Some(Register::EAX),
        Kind::rax => Some(Register::RAX),
        Kind::st0 => Some(Register::ST0),
        Kind::sti_opcode => Some(Register::ST0 + (1 + number % 3)),
        _ => None,
    };
    fixed.or_else(|| match name.split('_').next()? {
        "r8" => Some(byte_register(number, high)),
        "r16" => Some(Register::AX + number),
        "r32" => Some(Register::EAX + number),
        "r64" => Some(Register::RAX + number),
        "xmm" => Some(Register::XMM0 + number),
        "ymm" => Some(Register::YMM0 + number),
        "mm" => Some(Register::MM0 + number % 8),
        _ => None,
    })
}

pub fn immediate_kind(kind: Kind) -> Option<OpKind> {
    Some(match kind {
        Kind::imm8 | Kind::imm8_const_1 => OpKind::Immediate8,
        Kind::imm8sex16 => OpKind::Immediate8to16,
        Kind::imm8sex32 => OpKind::Immediate8to32,
        Kind::imm8sex64 => OpKind::Immediate8to64,
        Kind::imm16 => OpKind::Immediate16,
        Kind::imm32 => OpKind::Immediate32,
        Kind::imm32sex64 => OpKind::Immediate32to64,
        Kind::imm64 => OpKind::Immediate64,
        _ => return None,
    })
}

fn implicit_memory(kind: Kind) -> Option<OpKind> {
    match kind {
        Kind::seg_rSI => Some(OpKind::MemorySegRSI),
        Kind::es_rDI => Some(OpKind::MemoryESRDI),
        Kind::seg_rDI => Some(OpKind::MemorySegRDI),
        _ => None,
    }
}

/// Encodes one instruction of the form, or `None` when its operands cannot take this choice.
pub fn encode(
    code: Code,
    prefixes: &str,
    choice: &Choice,
    immediate: i64,
    ip: u64,
) -> Option<Vec<u8>> {
    let memory = prefixes.split(' ').any(|part| part == "m");
    let mut i = Instruction::default();
    i.set_code(code);
    for (n, &kind) in code.op_code().op_kinds().iter().enumerate() {
        let n = n as u32;
        let name = format!("{kind:?}");
        if let Some(op) = immediate_kind(kind) {
            i.set_op_kind(n, op);
            let value = if kind == Kind::imm8_const_1 {
                1
            } else {
                immediate
            };
            match kind {
                Kind::imm8 | Kind::imm8_const_1 => i.set_immediate8(value as u8),
                Kind::imm8sex16 | Kind::imm8sex32 | Kind::imm8sex64 => {
                    i.set_immediate_i64(n, i64::from(value as i8));
                }
                Kind::imm16 => i.set_immediate_i64(n, i64::from(value as u16)),
                Kind::imm32 => i.set_immediate_i64(n, i64::from(value as u32)),
                Kind::imm32sex64 => i.set_immediate_i64(n, i64::from(value as i32)),
                _ => i.set_immediate_i64(n, value),
            }
        } else if let Some(op) = implicit_memory(kind) {
            i.set_op_kind(n, op);
        } else if kind == Kind::mem || (memory && name.ends_with("_or_mem")) {
            i.set_op_kind(n, OpKind::Memory);
            i.set_memory_base(Register::RAX + choice.base);
        } else {
            i.set_op_kind(n, OpKind::Register);
            let number = choice.pool[n as usize];
            i.set_op_register(n, register(kind, number, choice.high)?);
        }
    }
    i.set_has_lock_prefix(prefixes.contains("lock"));
    i.set_has_repne_prefix(prefixes.contains("repne"));
    i.set_has_rep_prefix(prefixes.split(' ').any(|part| part == "rep"));
    let mut encoder = Encoder::new(64);
    encoder.encode(&i, ip).ok()?;
    Some(encoder.take_buffer())
}
