//! What the wave model needs to know of each instruction before it emits anything: its name,
//! its encoding, the instructions that may follow it, the register words it reads as scalar
//! values and writes, and for a vector instruction that writes a lane mask (a compare, a
//! carry), whether any scalar read can see that mask (`full`).
//!
//! A mask no scalar read can see is written lane by lane: each invocation keeps its own bit
//! in its own copy of the word, which is all a per-lane reader (`v_cndmask_b32`, a carry-in,
//! `EXEC` for a vector instruction) looks at. A mask a scalar read may see is exchanged
//! between the wave's two halves (`plan.rs`), so every invocation holds the whole word. The
//! liveness below decides which, per definition, over the program's own control flow.

use super::facts_uses::{defs, mask_dests, uses};
use crate::constants::SOPP_BRANCHES;
use crate::constants::opcodes::sopp;
use crate::formats::branch_target;
use crate::model::{Class, Error, Generation, Instruction};

/// VOP3's encoding prefix.
const VOP3_PREFIX: u32 = 0x34;

pub(super) struct Facts {
    pub names: Vec<String>,
    pub vop3: Vec<bool>,
    /// The first register word of each lane-mask pair the instruction writes.
    pub masks: Vec<Vec<u32>>,
    /// Whether a scalar read may see the instruction's lane masks.
    pub full: Vec<bool>,
    /// The raw first dword of each instruction (bits the decoder doesn't keep).
    pub words: Vec<u32>,
    /// The instructions that may follow each one.
    pub next: Vec<Vec<usize>>,
}

fn refused(instruction: &Instruction, reason: &str) -> Error {
    let text = format!(
        "{} at byte 0x{:x}: {reason}",
        instruction.mnemonic(),
        instruction.offset
    );
    Error::decode(Generation::Gfx7, instruction.offset, "wave model", text)
}

impl Facts {
    pub fn of(instructions: &[Instruction], code: &[u8]) -> Result<Self, Error> {
        let index_of = |offset: usize| instructions.iter().position(|it| it.offset == offset);
        let mut next = Vec::with_capacity(instructions.len());
        for (index, instruction) in instructions.iter().enumerate() {
            let ends = instruction.class == Class::Sopp && instruction.opcode == sopp::S_ENDPGM;
            let mut after = Vec::new();
            if let Some(target) = branch_target(instruction) {
                let found = index_of(target)
                    .ok_or_else(|| refused(instruction, "branches outside the program"))?;
                after.push(found);
            }
            let always = instruction.class == Class::Sopp && instruction.opcode == sopp::S_BRANCH;
            if !ends && !always && index + 1 < instructions.len() {
                after.push(index + 1);
            }
            next.push(after);
        }
        let words: Vec<u32> = instructions
            .iter()
            .map(|it| {
                let bytes = code.get(it.offset..it.offset + 4).unwrap_or(&[0; 4]);
                u32::from_le_bytes(bytes.try_into().unwrap_or([0; 4]))
            })
            .collect();
        let names: Vec<String> = instructions.iter().map(Instruction::mnemonic).collect();
        let vop3: Vec<bool> = (instructions.iter().zip(&words))
            .map(|(it, word)| it.class == Class::Vop && word >> 26 == VOP3_PREFIX)
            .collect();
        let mut masks = Vec::with_capacity(instructions.len());
        let (mut reads, mut writes) = (Vec::new(), Vec::new());
        for (index, instruction) in instructions.iter().enumerate() {
            let shape = (instruction, names[index].as_str(), vop3[index]);
            masks.push(mask_dests(shape));
            reads.push(uses(shape));
            writes.push(defs(shape));
        }
        let live_out = liveness(&next, &reads, &writes);
        let full = (masks.iter().zip(&live_out))
            .map(|(pairs, live)| {
                let words = pairs.iter().map(|first| 3u128 << first);
                words.fold(0, |all, pair| all | pair) & live != 0
            })
            .collect();
        Ok(Self {
            names,
            vop3,
            masks,
            full,
            words,
            next,
        })
    }

    /// Whether instruction `index` is a branch the plan turns into a segment's exit.
    pub fn branches(instruction: &Instruction) -> bool {
        instruction.class == Class::Sopp && SOPP_BRANCHES.contains(&instruction.opcode)
    }
}

/// The register words each instruction's successors may read as scalars before writing.
fn liveness(next: &[Vec<usize>], reads: &[u128], writes: &[u128]) -> Vec<u128> {
    let mut live_in = vec![0u128; next.len()];
    let mut live_out = vec![0u128; next.len()];
    let mut changed = true;
    while changed {
        changed = false;
        for index in (0..next.len()).rev() {
            let out = next[index].iter().fold(0, |all, &it| all | live_in[it]);
            let inside = reads[index] | (out & !writes[index]);
            if out != live_out[index] || inside != live_in[index] {
                (live_out[index], live_in[index]) = (out, inside);
                changed = true;
            }
        }
    }
    live_out
}
