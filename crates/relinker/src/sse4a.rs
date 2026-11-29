use iced_x86::{Instruction, Mnemonic, Register};

use crate::RelinkError;

pub fn emit(instruction: &Instruction, file: &str) -> Result<Vec<u8>, RelinkError> {
    let destination = xmm_id(instruction.op0_register()).ok_or_else(|| error(file, instruction))?;
    let immediate = (instruction.op_count() > 2).then(|| {
        u32::from(instruction.immediate8()) | (u32::from(instruction.immediate8_2nd()) << 8)
    });
    let source = if instruction.mnemonic() == Mnemonic::Extrq {
        destination
    } else {
        xmm_id(instruction.op1_register()).ok_or_else(|| error(file, instruction))?
    };
    let mut code = vec![0x48, 0x8D, 0xA4, 0x24, 0x00, 0xFF, 0xFF, 0xFF];
    movdqu(&mut code, true, destination, 0);
    movdqu(&mut code, true, source, 16);
    code.extend_from_slice(&[
        0x9C, 0x50, 0x53, 0x51, 0x52, 0x41, 0x50, 0x41, 0x51, 0x41, 0x52,
    ]);
    match instruction.mnemonic() {
        Mnemonic::Insertq => insertq(&mut code, immediate),
        Mnemonic::Extrq => extrq(&mut code, immediate),
        _ => return Err(error(file, instruction)),
    }
    code.extend_from_slice(&[
        0x41, 0x5A, 0x41, 0x59, 0x41, 0x58, 0x5A, 0x59, 0x5B, 0x58, 0x9D,
    ]);
    movdqu(&mut code, false, destination, 0);
    code.extend_from_slice(&[0x48, 0x8D, 0xA4, 0x24, 0x00, 0x01, 0x00, 0x00]);
    Ok(code)
}

fn insertq(code: &mut Vec<u8>, immediate: Option<u32>) {
    loads(code, 64, 80, 88, immediate);
    controls(code);
    code.extend_from_slice(&[
        0x4D, 0x89, 0xCA, // mov r10,r9 (unshifted mask)
        0x4C, 0x21, 0xD3, // and rbx,r10
        0x4C, 0x89, 0xC1, // mov rcx,r8
        0x49, 0xD3, 0xE1, // shl r9,cl
        0x48, 0xD3, 0xE3, // shl rbx,cl
        0x49, 0xF7, 0xD1, // not r9
        0x4C, 0x21, 0xC8, // and rax,r9
        0x48, 0x09, 0xD8, // or rax,rbx
        0x48, 0x89, 0x44, 0x24, 0x40,
    ]);
}

fn extrq(code: &mut Vec<u8>, immediate: Option<u32>) {
    loads(code, 64, 80, 80, immediate);
    controls(code);
    code.extend_from_slice(&[
        0x4C, 0x89, 0xC1, // mov rcx,r8
        0x48, 0xD3, 0xE8, // shr rax,cl
        0x4C, 0x21, 0xC8, // and rax,r9
        0x48, 0x89, 0x44, 0x24, 0x40, 0x48, 0xC7, 0x44, 0x24, 0x48, 0, 0, 0, 0,
    ]);
}

fn loads(code: &mut Vec<u8>, destination: u8, source: u8, controls: u8, immediate: Option<u32>) {
    code.extend_from_slice(&[0x48, 0x8B, 0x44, 0x24, destination]);
    code.extend_from_slice(&[0x48, 0x8B, 0x5C, 0x24, source]);
    if let Some(value) = immediate {
        code.push(0xBA);
        code.extend_from_slice(&value.to_le_bytes());
    } else {
        code.extend_from_slice(&[0x48, 0x8B, 0x54, 0x24, controls]);
    }
}

fn controls(code: &mut Vec<u8>) {
    code.extend_from_slice(&[
        0x49, 0x89, 0xD0, 0x49, 0xC1, 0xE8, 8, 0x41, 0x83, 0xE0, 0x3F, 0x49, 0x89, 0xD2, 0x41,
        0x83, 0xE2, 0x3F, 0x49, 0xC7, 0xC1, 0xFF, 0xFF, 0xFF, 0xFF, 0x4D, 0x85, 0xD2, 0x74, 9,
        0x4C, 0x89, 0xD1, 0x49, 0xD3, 0xE1, 0x49, 0xF7, 0xD1,
    ]);
}

fn movdqu(code: &mut Vec<u8>, store: bool, register: u8, displacement: u8) {
    code.push(0xF3);
    if register >= 8 {
        code.push(0x44);
    }
    code.extend_from_slice(&[0x0F, if store { 0x7F } else { 0x6F }]);
    code.extend_from_slice(&[0x44 | ((register & 7) << 3), 0x24, displacement]);
}

fn xmm_id(register: Register) -> Option<u8> {
    let value = register as u32;
    let first = Register::XMM0 as u32;
    (first..first + 16)
        .contains(&value)
        .then_some((value - first) as u8)
}

fn error(file: &str, instruction: &Instruction) -> RelinkError {
    RelinkError::new(
        file,
        instruction.ip(),
        "SSE4a operands",
        "only register EXTRQ/INSERTQ forms are statically supported",
    )
}
