//! Instruction and native-patch class accounting.

use iced_x86::{EncodingKind, Instruction, Mnemonic, OpKind, Register};

use crate::constants::NEAR_JUMP_BYTES;
use crate::model::PatchCounts;

pub fn count(instruction: &Instruction, totals: &mut PatchCounts) {
    let mut jump_patch = false;
    if has_memory(instruction) && instruction.memory_segment() == Register::FS {
        totals.fs_memory += 1;
        jump_patch = true;
    }
    match instruction.mnemonic() {
        Mnemonic::Extrq | Mnemonic::Insertq => {
            totals.sse4a += 1;
            jump_patch = true;
        }
        Mnemonic::Syscall
        | Mnemonic::Sysenter
        | Mnemonic::Int
        | Mnemonic::Int1
        | Mnemonic::Int3
        | Mnemonic::Into => totals.raw_system += 1,
        Mnemonic::Clflush | Mnemonic::Clflushopt | Mnemonic::Clwb => totals.cache_flush += 1,
        Mnemonic::Monitorx | Mnemonic::Mwaitx | Mnemonic::Clzero | Mnemonic::Rdpru => {
            totals.amd_only += 1;
            jump_patch = true;
        }
        _ => {}
    }
    match instruction.encoding() {
        EncodingKind::VEX => totals.avx += 1,
        EncodingKind::EVEX | EncodingKind::MVEX => totals.avx512 += 1,
        EncodingKind::XOP => {
            totals.avx += 1;
            totals.amd_only += 1;
            jump_patch = true;
        }
        _ => classify_legacy(instruction, totals),
    }
    if jump_patch && instruction.len() < NEAR_JUMP_BYTES {
        totals.short_sites += 1;
    }
}

pub fn red_zone_operand(instruction: &Instruction) -> bool {
    has_memory(instruction)
        && instruction.memory_base() == Register::RSP
        && (instruction.memory_displacement64() as i64) < 0
}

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

fn classify_legacy(instruction: &Instruction, totals: &mut PatchCounts) {
    let code = format!("{:?}", instruction.code()).to_ascii_lowercase();
    if code.contains("xmm") {
        totals.scalar_sse += 1;
    }
    if code.contains("mm_m")
        || code.starts_with('f')
        || matches!(
            instruction.mnemonic(),
            Mnemonic::Fld
                | Mnemonic::Fst
                | Mnemonic::Fstp
                | Mnemonic::Fadd
                | Mnemonic::Fsub
                | Mnemonic::Fmul
                | Mnemonic::Fdiv
        )
    {
        totals.x87_mmx += 1;
    }
}
