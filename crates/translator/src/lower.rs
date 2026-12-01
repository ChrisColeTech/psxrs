use iced_x86::{Instruction, Mnemonic, OpKind};

use crate::TranslateError;
use crate::flags;
use crate::operand::{effective_address, immediate, register, width};

pub enum Lowered {
    /// Code that can go on to the next instruction. It may also stop, under a condition.
    Code(String),
    /// Code that always ends the function.
    Stop(String),
    Branch {
        condition: Option<&'static str>,
        target: u64,
    },
    Call(u64),
    /// How far the return moves rsp: the return address, and `ret imm16`'s immediate.
    Return(u64),
    IndirectJump(String),
    IndirectCall(String),
    ExpressionBranch {
        expression: String,
        target: u64,
    },
    Unsupported(u32, String),
}

pub fn lower(instruction: &Instruction) -> Result<Lowered, TranslateError> {
    if let Some(lowered) = crate::simd::lower(instruction)? {
        return Ok(lowered);
    }
    if let Some(lowered) = crate::x87::lower(instruction)? {
        return Ok(lowered);
    }
    if let Some(lowered) = crate::lower_extra::lower(instruction) {
        return lowered;
    }
    let m = instruction.mnemonic();
    if let Some(cc) = flags::condition(m) {
        return Ok(Lowered::Branch {
            condition: Some(cc),
            target: instruction.near_branch_target(),
        });
    }
    match m {
        Mnemonic::Mov | Mnemonic::Movzx | Mnemonic::Movsx | Mnemonic::Movsxd => mov(instruction),
        Mnemonic::Lea => lea(instruction),
        Mnemonic::Add
        | Mnemonic::Sub
        | Mnemonic::Adc
        | Mnemonic::Sbb
        | Mnemonic::And
        | Mnemonic::Or
        | Mnemonic::Xor
        | Mnemonic::Cmp
        | Mnemonic::Test => crate::lower_alu::binary(instruction),
        Mnemonic::Not | Mnemonic::Neg | Mnemonic::Inc | Mnemonic::Dec => {
            crate::lower_alu::unary(instruction)
        }
        Mnemonic::Shl
        | Mnemonic::Sal
        | Mnemonic::Shr
        | Mnemonic::Sar
        | Mnemonic::Rol
        | Mnemonic::Ror
        | Mnemonic::Rcl
        | Mnemonic::Rcr => crate::lower_alu::shift(instruction),
        Mnemonic::Imul | Mnemonic::Mul => crate::integer::multiply(instruction),
        Mnemonic::Div | Mnemonic::Idiv => crate::integer::divide(instruction),
        Mnemonic::Bt | Mnemonic::Btc | Mnemonic::Btr | Mnemonic::Bts => {
            crate::lower_bits::bit(instruction)
        }
        Mnemonic::Bsf | Mnemonic::Bsr | Mnemonic::Lzcnt | Mnemonic::Tzcnt | Mnemonic::Popcnt => {
            crate::lower_bits::scan(instruction)
        }
        Mnemonic::Push => crate::integer::push(instruction),
        Mnemonic::Pop => crate::integer::pop(instruction),
        Mnemonic::Jmp => branch(instruction),
        Mnemonic::Call => call(instruction),
        Mnemonic::Ret => Ok(Lowered::Return(8 + immediate(instruction, 0).unwrap_or(0))),
        _ if crate::condition::cmov(m).is_some() => {
            crate::condition::conditional_write(instruction, false)
        }
        _ if crate::condition::set(m).is_some() => {
            crate::condition::conditional_write(instruction, true)
        }
        Mnemonic::Syscall | Mnemonic::Sysenter => unsupported(instruction, 3),
        _ => unsupported(instruction, classify(instruction)),
    }
}

fn mov(i: &Instruction) -> Result<Lowered, TranslateError> {
    let dst_width = width(i, 0);
    let src_width = width(i, 1);
    let mut value = read(i, 1)?;
    if matches!(i.mnemonic(), Mnemonic::Movsx | Mnemonic::Movsxd) {
        value = format!("lx_sx({value}, {src_width})");
    }
    Ok(Lowered::Code(write(i, 0, &value, dst_width)?))
}

fn lea(i: &Instruction) -> Result<Lowered, TranslateError> {
    let address = effective_address(i)?;
    Ok(Lowered::Code(write(i, 0, &address, width(i, 0))?))
}

fn branch(i: &Instruction) -> Result<Lowered, TranslateError> {
    if matches!(
        i.op0_kind(),
        OpKind::NearBranch16 | OpKind::NearBranch32 | OpKind::NearBranch64
    ) {
        Ok(Lowered::Branch {
            condition: None,
            target: i.near_branch_target(),
        })
    } else {
        Ok(Lowered::IndirectJump(read(i, 0)?))
    }
}

fn call(i: &Instruction) -> Result<Lowered, TranslateError> {
    if matches!(
        i.op0_kind(),
        OpKind::NearBranch16 | OpKind::NearBranch32 | OpKind::NearBranch64
    ) {
        Ok(Lowered::Call(i.near_branch_target()))
    } else {
        Ok(Lowered::IndirectCall(read(i, 0)?))
    }
}

pub(crate) fn read(i: &Instruction, operand: u32) -> Result<String, TranslateError> {
    if let Some(value) = immediate(i, operand) {
        return Ok(format!("0x{value:x}ull"));
    }
    match i.op_kind(operand) {
        OpKind::Register => {
            let p = register(i.op_register(operand), i.ip())?;
            Ok(format!("(r{}>>{})&lx_mask({})", p.index, p.shift, p.width))
        }
        OpKind::Memory => Ok(format!(
            "lx_load(c,{}, {})",
            effective_address(i)?,
            width(i, operand) / 8
        )),
        _ => Err(TranslateError::new(
            i.ip(),
            "operand",
            format!("unsupported_{:?}", i.op_kind(operand)),
        )),
    }
}

pub(crate) fn write(
    i: &Instruction,
    operand: u32,
    value: &str,
    w: u32,
) -> Result<String, TranslateError> {
    match i.op_kind(operand) {
        OpKind::Register => {
            let p = register(i.op_register(operand), i.ip())?;
            Ok(if p.width == 64 || p.width == 32 {
                format!("r{}=({value})&lx_mask({});", p.index, p.width)
            } else {
                format!(
                    "r{}=(r{}&~(lx_mask({})<<{}))|((({value})&lx_mask({}))<<{});",
                    p.index, p.index, p.width, p.shift, p.width, p.shift
                )
            })
        }
        OpKind::Memory => Ok(format!(
            "lx_store(c,{}, {},{value});",
            effective_address(i)?,
            w / 8
        )),
        _ => Err(TranslateError::new(i.ip(), "destination", "not writable")),
    }
}

fn unsupported(i: &Instruction, class: u32) -> Result<Lowered, TranslateError> {
    Ok(Lowered::Unsupported(
        class,
        format!("unsupported_{:?}", i.mnemonic()).to_lowercase(),
    ))
}
fn classify(i: &Instruction) -> u32 {
    if format!("{:?}", i.mnemonic()).starts_with('F') {
        return 2;
    }
    let s = format!("{:?}", i.op0_register());
    if s.starts_with("XMM") || s.starts_with("YMM") {
        1
    } else if s.starts_with("ST") {
        2
    } else {
        5
    }
}
