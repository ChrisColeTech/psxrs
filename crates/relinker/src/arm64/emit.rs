//! Hand-encoded arm64 lowering for the native backend's B-0 probe: exactly five x86-64
//! shapes lowered to their AArch64 equivalents. Every encoding here is fixed by the Arm
//! Architecture Reference Manual (A64 base instructions) and is named by its field layout so
//! the unit tests can hold each emitted byte against the documented instruction.

use iced_x86::{Instruction, Mnemonic, OpKind, Register};

use crate::RelinkError;

/// `adds xd, xn, xm` (ADDS, shifted register, LSL #0): `sf=1` (64-bit), `op=0` (add), `S=1`.
/// The x86 `add` sets the status flags, so the probe sets them too; B-0 compares the four the
/// AArch64 NZCV holds (`CF`/`ZF`/`SF`/`OF`), not the two it does not (`AF`/`PF`).
const ADDS_SHIFTED_BASE: u32 = 0xAB00_0000;
/// `ldr xt, [xn, #imm]` (load register, unsigned immediate, 64-bit): `size=11`, `L=1`.
const LDR_UNSIGNED_BASE: u32 = 0xF940_0000;
/// `str xt, [xn, #imm]` (store register, unsigned immediate, 64-bit): `size=11`, `L=0`.
const STR_UNSIGNED_BASE: u32 = 0xF900_0000;
/// `b.<cond>` (conditional branch): the 4-bit condition sits in bits 3..0.
const B_COND_BASE: u32 = 0x5400_0000;
/// `bl` (branch with link): the signed 26-bit offset sits in bits 25..0.
const BL_BASE: u32 = 0x9400_0000;
/// `ret` (return to `x30`, the link register).
const RET_X30: u32 = 0xD65F_03C0;
/// The `je` condition code is `EQ` = 0b0000.
const COND_EQ: u32 = 0;
/// A 64-bit load/store scales its 12-bit unsigned immediate by 8 bytes.
const LDR_STR_SCALE: u64 = 8;
/// The largest 12-bit unsigned load/store immediate.
const IMM12_MASK: u64 = 0x0FFF;

/// Lower one supported x86-64 instruction to its arm64 bytes, or refuse by name.
pub fn translate(instruction: &Instruction, file: &str) -> Result<Vec<u8>, RelinkError> {
    let word = match instruction.mnemonic() {
        Mnemonic::Add => add_register(instruction, file)?,
        Mnemonic::Mov => move_load_store(instruction, file)?,
        Mnemonic::Je => conditional_branch(instruction, file)?,
        Mnemonic::Call => branch_link(instruction, file)?,
        Mnemonic::Ret => RET_X30,
        _ => return Err(unsupported(file, instruction)),
    };
    Ok(word.to_le_bytes().to_vec())
}

/// `add r64, r64` -> `adds xd, xd, xm`: the destination is both accumulator and addend; `S=1` so
/// the status flags the x86 `add` sets are reproduced (see `ADDS_SHIFTED_BASE`).
fn add_register(instruction: &Instruction, file: &str) -> Result<u32, RelinkError> {
    let destination =
        mapped_register(instruction.op0_register()).ok_or_else(|| unmapped(file, instruction))?;
    let source =
        mapped_register(instruction.op1_register()).ok_or_else(|| unmapped(file, instruction))?;
    Ok(ADDS_SHIFTED_BASE | (source << 16) | (destination << 5) | destination)
}

/// `mov r64, [r64+disp]` -> `ldr`, and `mov [r64+disp], r64` -> `str`.
fn move_load_store(instruction: &Instruction, file: &str) -> Result<u32, RelinkError> {
    match (instruction.op0_kind(), instruction.op1_kind()) {
        (OpKind::Register, OpKind::Memory) => {
            let target = mapped_register(instruction.op0_register())
                .ok_or_else(|| unmapped(file, instruction))?;
            let (base, offset) = memory_operand(instruction, file)?;
            Ok(LDR_UNSIGNED_BASE | (offset << 10) | (base << 5) | target)
        }
        (OpKind::Memory, OpKind::Register) => {
            let target = mapped_register(instruction.op1_register())
                .ok_or_else(|| unmapped(file, instruction))?;
            let (base, offset) = memory_operand(instruction, file)?;
            Ok(STR_UNSIGNED_BASE | (offset << 10) | (base << 5) | target)
        }
        _ => Err(unsupported(file, instruction)),
    }
}

/// A base-plus-offset memory operand with no index, valid for the one `ldr`/`str` form the
/// probe supports. Returns the base register and the scaled 12-bit immediate.
fn memory_operand(instruction: &Instruction, file: &str) -> Result<(u32, u32), RelinkError> {
    if instruction.memory_index() != Register::None {
        return Err(offset_error(
            file,
            instruction,
            "indexed addressing has no ldr/str lowering in the probe",
        ));
    }
    let base =
        mapped_register(instruction.memory_base()).ok_or_else(|| unmapped(file, instruction))?;
    let displacement = instruction.memory_displacement64();
    if !displacement.is_multiple_of(LDR_STR_SCALE) {
        return Err(offset_error(
            file,
            instruction,
            "64-bit displacement must be 8-byte aligned",
        ));
    }
    let offset = displacement / LDR_STR_SCALE;
    if offset > IMM12_MASK {
        return Err(offset_error(
            file,
            instruction,
            "displacement out of the unsigned 12-bit ldr/str range",
        ));
    }
    Ok((base, offset as u32))
}

/// `je rel8` -> `b.eq`; the AArch64 branch offset counts 4-byte words from the branch's PC.
fn conditional_branch(instruction: &Instruction, file: &str) -> Result<u32, RelinkError> {
    let offset = branch_offset(instruction, 19, "arm64 conditional branch", file)?;
    Ok(B_COND_BASE | (offset << 5) | COND_EQ)
}

/// `call` -> `bl`; `bl` reaches +/-128 MiB and writes the return address to `x30`.
fn branch_link(instruction: &Instruction, file: &str) -> Result<u32, RelinkError> {
    let offset = branch_offset(instruction, 26, "arm64 branch link", file)?;
    Ok(BL_BASE | offset)
}

/// The signed word offset of a branch, checked against the field width in bits.
fn branch_offset(
    instruction: &Instruction,
    bits: u32,
    field: &'static str,
    file: &str,
) -> Result<u32, RelinkError> {
    let pc = i128::from(instruction.ip());
    let target = i128::from(instruction.near_branch_target());
    let delta = target - pc;
    if delta % 4 != 0 {
        return Err(RelinkError::new(
            file,
            instruction.ip(),
            field,
            "branch target is not 4-byte aligned",
        ));
    }
    let words = delta / 4;
    let limit = 1i128 << (bits - 1);
    if words < -limit || words >= limit {
        return Err(RelinkError::new(
            file,
            instruction.ip(),
            field,
            format!("branch offset out of a {bits}-bit signed range"),
        ));
    }
    Ok((words as u32) & ((1u32 << bits) - 1))
}

/// The x86-64 registers the probe maps, by their System V role. `rax` (return) and `rdi`
/// (first argument) both lower to `x0` -- arm64's return and first-argument register -- and the
/// probe's self-contained functions never need both live at once. A register allocator is B-1.
fn mapped_register(register: Register) -> Option<u32> {
    match register {
        Register::RAX | Register::RDI => Some(0),
        Register::RSI => Some(1),
        Register::RDX => Some(2),
        Register::RCX => Some(3),
        Register::R8 => Some(4),
        Register::R9 => Some(5),
        _ => None,
    }
}

fn unsupported(file: &str, instruction: &Instruction) -> RelinkError {
    RelinkError::new(
        file,
        instruction.ip(),
        "arm64 lowering",
        format!("no arm64 lowering for {:?}", instruction.mnemonic()),
    )
}

fn unmapped(file: &str, instruction: &Instruction) -> RelinkError {
    RelinkError::new(
        file,
        instruction.ip(),
        "arm64 lowering register",
        "only the probe's rax/rdi/rsi/rdx/rcx/r8/r9 map to x0..=x5",
    )
}

fn offset_error(file: &str, instruction: &Instruction, detail: &str) -> RelinkError {
    RelinkError::new(file, instruction.ip(), "arm64 load/store offset", detail)
}
