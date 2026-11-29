use iced_x86::{Instruction, Mnemonic, OpKind, Register};

use crate::{PatchClass, RelinkError};

pub fn emit(
    class: PatchClass,
    instruction: &Instruction,
    file: &str,
    ip: u64,
    tls_slot: u64,
) -> Result<Vec<u8>, RelinkError> {
    match class {
        PatchClass::FsMemory => fs(instruction, file, ip, tls_slot),
        PatchClass::Sse4aBitfield => crate::sse4a::emit(instruction, file),
        PatchClass::CacheFlush => Ok(vec![0x90; instruction.len()]),
        PatchClass::AmdOnly => amd(instruction, file),
        PatchClass::RawSystem => Err(RelinkError::new(
            file,
            instruction.ip(),
            "raw system instruction",
            "requires the named R2 syscall dispatcher",
        )),
    }
}

fn amd(instruction: &Instruction, file: &str) -> Result<Vec<u8>, RelinkError> {
    match instruction.mnemonic() {
        Mnemonic::Monitorx => Ok(vec![0x0F, 0x1F, 0x00]),
        Mnemonic::Mwaitx => Ok(vec![0xF3, 0x90, 0x90]),
        Mnemonic::Clzero => Ok(clzero()),
        _ => Err(RelinkError::new(
            file,
            instruction.ip(),
            "AMD-only instruction",
            format!("no static lowering for {:?}", instruction.mnemonic()),
        )),
    }
}

fn clzero() -> Vec<u8> {
    vec![
        0x48, 0x8D, 0x64, 0x24, 0x80, // lea rsp,[rsp-128]
        0x9C, 0x50, 0x57, 0x51, // save flags, rax, rdi, rcx
        0x48, 0x89, 0xC7, // mov rdi,rax
        0x48, 0x83, 0xE7, 0xC0, // and rdi,-64
        0x31, 0xC0, // xor eax,eax
        0xB9, 8, 0, 0, 0, // mov ecx,8
        0xF3, 0x48, 0xAB, // rep stosq
        0x59, 0x5F, 0x58, 0x9D, // restore
        0x48, 0x8D, 0xA4, 0x24, 0x80, 0, 0, 0, // lea rsp,[rsp+128]
    ]
}

fn fs(
    instruction: &Instruction,
    file: &str,
    ip: u64,
    tls_slot: u64,
) -> Result<Vec<u8>, RelinkError> {
    if instruction.memory_base() != Register::None || instruction.memory_index() != Register::None {
        return Err(fs_error(file, instruction, "indexed FS operand"));
    }
    let displacement = instruction.memory_displacement64() as u32;
    let destination = register_id(instruction.op0_register());
    let scratch = if destination == Some(11) { 10 } else { 11 };
    let mut code = vec![0x48, 0x8D, 0x64, 0x24, 0x80];
    push(&mut code, scratch);
    code.push(0x9C);
    let load_at = ip + code.len() as u64;
    rip_load(&mut code, scratch, load_at, tls_slot)?;
    code.push(0x9D);
    match instruction.mnemonic() {
        Mnemonic::Mov if destination.is_some() => mov_load(
            &mut code,
            destination.unwrap_or_default(),
            scratch,
            displacement,
        ),
        Mnemonic::Mov
            if matches!(
                instruction.op1_kind(),
                OpKind::Immediate32 | OpKind::Immediate32to64
            ) =>
        {
            mov_store_imm(&mut code, scratch, displacement, instruction.immediate32())
        }
        _ => {
            return Err(fs_error(
                file,
                instruction,
                &format!("non-MOV FS operation {:?}", instruction.mnemonic()),
            ));
        }
    }
    pop(&mut code, scratch);
    code.extend_from_slice(&[0x48, 0x8D, 0xA4, 0x24, 0x80, 0, 0, 0]);
    Ok(code)
}

fn rip_load(
    code: &mut Vec<u8>,
    register: u8,
    instruction_ip: u64,
    target: u64,
) -> Result<(), RelinkError> {
    code.push(0x48 | if register >= 8 { 4 } else { 0 });
    code.extend_from_slice(&[0x8B, 0x05 | ((register & 7) << 3)]);
    let next = instruction_ip + 7;
    let displacement = i32::try_from(target as i128 - next as i128).map_err(|_| {
        RelinkError::new("module", instruction_ip, "TLS slot", "outside rel32 range")
    })?;
    code.extend_from_slice(&displacement.to_le_bytes());
    Ok(())
}

fn mov_load(code: &mut Vec<u8>, destination: u8, base: u8, displacement: u32) {
    code.push(0x48 | if destination >= 8 { 4 } else { 0 } | if base >= 8 { 1 } else { 0 });
    code.extend_from_slice(&[0x8B, 0x80 | ((destination & 7) << 3) | (base & 7)]);
    code.extend_from_slice(&displacement.to_le_bytes());
}

fn mov_store_imm(code: &mut Vec<u8>, base: u8, displacement: u32, immediate: u32) {
    if base >= 8 {
        code.push(0x41);
    }
    code.extend_from_slice(&[0xC7, 0x80 | (base & 7)]);
    code.extend_from_slice(&displacement.to_le_bytes());
    code.extend_from_slice(&immediate.to_le_bytes());
}

fn register_id(register: Register) -> Option<u8> {
    let full = register.full_register() as u32;
    let first = Register::RAX as u32;
    (first..first + 16)
        .contains(&full)
        .then_some((full - first) as u8)
}

fn push(code: &mut Vec<u8>, register: u8) {
    if register >= 8 {
        code.push(0x41);
    }
    code.push(0x50 + (register & 7));
}

fn pop(code: &mut Vec<u8>, register: u8) {
    if register >= 8 {
        code.push(0x41);
    }
    code.push(0x58 + (register & 7));
}

fn fs_error(file: &str, instruction: &Instruction, detail: &str) -> RelinkError {
    RelinkError::new(file, instruction.ip(), "FS lowering", detail)
}
