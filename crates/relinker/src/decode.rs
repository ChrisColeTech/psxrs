//! One-pass synthetic x86-64 patch census.

use crate::constants::NEAR_JUMP_BYTES;
use crate::{PatchAction, PatchClass, PatchError, PatchRecord};
use iced_x86::{Decoder, DecoderOptions, Instruction, Mnemonic, OpKind, Register};

fn has_memory(instruction: &Instruction) -> bool {
    (0..instruction.op_count()).any(|operand| {
        matches!(
            instruction.op_kind(operand),
            OpKind::Memory
                | OpKind::MemorySegSI
                | OpKind::MemorySegESI
                | OpKind::MemorySegRSI
                | OpKind::MemoryESDI
                | OpKind::MemoryESEDI
                | OpKind::MemoryESRDI
        )
    })
}

fn jump_action(length: usize) -> PatchAction {
    if length >= NEAR_JUMP_BYTES {
        PatchAction::DirectJump
    } else {
        PatchAction::BlockCopyRequired
    }
}

fn classes(instruction: &Instruction) -> Vec<(PatchClass, PatchAction)> {
    let mut found = Vec::new();
    if has_memory(instruction) && instruction.memory_segment() == Register::FS {
        found.push((PatchClass::FsMemory, jump_action(instruction.len())));
    }
    match instruction.mnemonic() {
        Mnemonic::Extrq | Mnemonic::Insertq => {
            found.push((PatchClass::Sse4aBitfield, jump_action(instruction.len())))
        }
        Mnemonic::Syscall
        | Mnemonic::Sysenter
        | Mnemonic::Int
        | Mnemonic::Int1
        | Mnemonic::Int3
        | Mnemonic::Into => {
            found.push((PatchClass::RawSystem, PatchAction::RuntimeTrapRequired));
        }
        Mnemonic::Clflush | Mnemonic::Clflushopt | Mnemonic::Clwb => found.push((
            PatchClass::CacheFlush,
            PatchAction::ReplaceWithSameLengthNop,
        )),
        Mnemonic::Monitorx | Mnemonic::Mwaitx => {
            found.push((PatchClass::AmdOnly, PatchAction::ReplaceWithSameLengthNop))
        }
        Mnemonic::Clzero | Mnemonic::Rdpru => {
            found.push((PatchClass::AmdOnly, jump_action(instruction.len())));
        }
        _ => {}
    }
    found
}

/// Decode `code` at `base` and return every native-backend patch site by class.
pub fn plan_patches(base: u64, code: &[u8]) -> Result<Vec<PatchRecord>, PatchError> {
    let mut decoder = Decoder::with_ip(64, code, base, DecoderOptions::NONE);
    let mut records = Vec::new();
    while decoder.can_decode() {
        let instruction = decoder.decode();
        let offset = instruction.ip().saturating_sub(base) as usize;
        if instruction.is_invalid() {
            return Err(PatchError {
                offset,
                reason: "invalid instruction",
            });
        }
        let end = offset + instruction.len();
        for (class, action) in classes(&instruction) {
            records.push(PatchRecord {
                offset,
                address: instruction.ip(),
                instruction: format!("{:?}", instruction.mnemonic()).to_ascii_lowercase(),
                class,
                action,
                original: code[offset..end].to_vec(),
            });
        }
    }
    Ok(records)
}
