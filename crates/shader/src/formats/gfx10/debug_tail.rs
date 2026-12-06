//! A debugger's handler after a program's last `s_endpgm`. GTA VI's mesh programs branch to
//! one with `s_cbranch_cdbgsys`, which is never taken outside a debugger
//! (`lower/program_control.rs`), and the handler (`s_swappc_b64` into the debugger, then a
//! branch back into the program) ends the code. Nothing else can reach it, so it is dropped:
//! when every instruction after the last `s_endpgm` is reached only from a
//! conditional-debug branch, the program ends at that `s_endpgm`.

use crate::constants::DWORD_BYTES;
use crate::constants::gfx10_opcodes::sopp;
use crate::model::gfx10::{Control, Encoding, Instruction};

const BRANCHES: [u16; 7] = [
    sopp::S_BRANCH,
    sopp::S_CBRANCH_SCC0,
    sopp::S_CBRANCH_SCC1,
    sopp::S_CBRANCH_VCCZ,
    sopp::S_CBRANCH_VCCNZ,
    sopp::S_CBRANCH_EXECZ,
    sopp::S_CBRANCH_EXECNZ,
];
const DEBUG_BRANCHES: [u16; 4] = [
    sopp::S_CBRANCH_CDBGSYS,
    sopp::S_CBRANCH_CDBGUSER,
    sopp::S_CBRANCH_CDBGSYS_OR_USER,
    sopp::S_CBRANCH_CDBGSYS_AND_USER,
];

/// Where a SOPP branch goes: the next instruction plus its signed dword count.
fn target(instruction: &Instruction) -> Option<usize> {
    let Control::Immediate(count) = instruction.control else {
        return None;
    };
    let next = instruction.offset + usize::from(instruction.dwords) * DWORD_BYTES;
    let distance = isize::from(count as i16) * DWORD_BYTES as isize;
    next.checked_add_signed(distance)
}

fn branch_in(instruction: &Instruction, numbers: &[u16]) -> bool {
    instruction.encoding == Encoding::Sopp && numbers.contains(&instruction.opcode)
}

/// The instructions up to and including the last `s_endpgm` when what follows it is a
/// debugger's handler; `None` otherwise.
pub(super) fn without_handler(decoded: &[Instruction]) -> Option<usize> {
    let ends = |it: &Instruction| (it.encoding, it.opcode) == (Encoding::Sopp, sopp::S_ENDPGM);
    let last_end = decoded.iter().rposition(ends)?;
    let tail = decoded.get(last_end + 1..)?;
    let start = tail.first()?.offset;
    let body = &decoded[..=last_end];
    let entered = body
        .iter()
        .any(|it| branch_in(it, &DEBUG_BRANCHES) && target(it) == Some(start));
    let reached = |it: &Instruction| branch_in(it, &BRANCHES) && target(it) >= Some(start);
    (entered && !body.iter().any(reached)).then_some(last_end + 1)
}
