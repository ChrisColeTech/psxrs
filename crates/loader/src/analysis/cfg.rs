//! Bounded reachable-instruction and conservative control-flow discovery.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use iced_x86::{Decoder, DecoderOptions, FlowControl, Instruction};

use super::patches;
use crate::constants::{MAX_FUNCTIONS, MAX_INSTRUCTIONS, MAX_JUMP_TABLE_ENTRIES};
use crate::formats::address;
use crate::model::{Counts, ElfImage, Error, PatchCounts};

pub struct Analysis {
    pub counts: Counts,
    pub patches: PatchCounts,
    pub code_extents: BTreeMap<u64, usize>,
    pub functions: BTreeSet<u64>,
}
pub fn analyze(image: &ElfImage, data: &[u8], seeds: &[u64]) -> Result<Analysis, Error> {
    let mut functions: BTreeSet<u64> = seeds.iter().copied().collect();
    let mut queued: BTreeSet<u64> = functions.clone();
    let mut blocks: VecDeque<u64> = seeds.iter().copied().collect();
    let mut decoded = BTreeMap::<u64, usize>::new();
    let mut counts = Counts::default();
    let mut patch_counts = PatchCounts::default();
    while let Some(block) = blocks.pop_front() {
        let Some(code) = address::executable_bytes(image, data, block) else {
            continue;
        };
        let mut decoder = Decoder::with_ip(64, code, block, DecoderOptions::NONE);
        while decoder.can_decode() {
            let instruction = decoder.decode();
            if instruction.is_invalid() || decoded.contains_key(&instruction.ip()) {
                break;
            }
            if counts.instructions >= MAX_INSTRUCTIONS {
                return Err(Error::new(
                    &image.file,
                    instruction.ip(),
                    "instruction census",
                    "instruction limit exceeded",
                ));
            }
            decoded.insert(instruction.ip(), instruction.len());
            counts.instructions += 1;
            counts.decoded_bytes += instruction.len() as u64;
            patches::count(&instruction, &mut patch_counts);
            let stop = visit_edges(
                image,
                data,
                &instruction,
                &mut counts,
                &mut functions,
                &mut queued,
                &mut blocks,
            )?;
            if stop {
                break;
            }
        }
    }
    counts.functions = functions.len() as u64;
    let executable_bytes: u64 = image
        .segments
        .iter()
        .filter(|segment| segment.executable())
        .map(|segment| segment.file_size)
        .sum();
    counts.unknown_executable_bytes = executable_bytes.saturating_sub(counts.decoded_bytes);
    patch_counts.red_zone_leaves = functions
        .iter()
        .filter(|root| red_zone_leaf(image, data, **root))
        .count() as u64;
    Ok(Analysis {
        counts,
        patches: patch_counts,
        code_extents: decoded,
        functions,
    })
}
#[allow(clippy::too_many_arguments)]
fn visit_edges(
    image: &ElfImage,
    data: &[u8],
    instruction: &Instruction,
    counts: &mut Counts,
    functions: &mut BTreeSet<u64>,
    queued: &mut BTreeSet<u64>,
    blocks: &mut VecDeque<u64>,
) -> Result<bool, Error> {
    match instruction.flow_control() {
        FlowControl::Call => {
            let target = instruction.near_branch_target();
            add_target(image, target, blocks, queued);
            if image.executable_segment(target).is_some() {
                functions.insert(target);
                check_functions(image, functions.len(), instruction.ip())?;
            }
            counts.direct_edges += 1;
            Ok(false)
        }
        FlowControl::ConditionalBranch => {
            add_target(image, instruction.near_branch_target(), blocks, queued);
            add_target(image, instruction.next_ip(), blocks, queued);
            counts.direct_edges += 2;
            Ok(true)
        }
        FlowControl::UnconditionalBranch => {
            add_target(image, instruction.near_branch_target(), blocks, queued);
            counts.direct_edges += 1;
            Ok(true)
        }
        FlowControl::IndirectCall => {
            counts.indirect_calls += 1;
            Ok(false)
        }
        FlowControl::IndirectBranch => {
            counts.indirect_jumps += 1;
            jump_table(image, data, instruction, counts, queued, blocks);
            Ok(true)
        }
        FlowControl::Return | FlowControl::Interrupt | FlowControl::Exception => Ok(true),
        _ => Ok(false),
    }
}

fn add_target(
    image: &ElfImage,
    target: u64,
    blocks: &mut VecDeque<u64>,
    queued: &mut BTreeSet<u64>,
) {
    if image.executable_segment(target).is_some() && queued.insert(target) {
        blocks.push_back(target);
    }
}

fn jump_table(
    image: &ElfImage,
    data: &[u8],
    instruction: &Instruction,
    counts: &mut Counts,
    queued: &mut BTreeSet<u64>,
    blocks: &mut VecDeque<u64>,
) {
    if !instruction.is_ip_rel_memory_operand() {
        return;
    }
    let table = instruction.ip_rel_memory_address();
    for index in 0..MAX_JUMP_TABLE_ENTRIES {
        let address_at = table.saturating_add((index * 8) as u64);
        let Ok(raw) = address::virtual_bytes(image, data, address_at, 8, "jump table") else {
            break;
        };
        let mut value = [0u8; 8];
        value.copy_from_slice(raw);
        let target = u64::from_le_bytes(value);
        if image.executable_segment(target).is_none() {
            break;
        }
        counts.jump_table_candidates += 1;
        add_target(image, target, blocks, queued);
    }
}

fn check_functions(image: &ElfImage, count: usize, at: u64) -> Result<(), Error> {
    if count > MAX_FUNCTIONS {
        Err(Error::new(
            &image.file,
            at,
            "function roots",
            "function limit exceeded",
        ))
    } else {
        Ok(())
    }
}

fn red_zone_leaf(image: &ElfImage, data: &[u8], root: u64) -> bool {
    let Some(code) = address::executable_bytes(image, data, root) else {
        return false;
    };
    let mut decoder = Decoder::with_ip(64, code, root, DecoderOptions::NONE);
    let mut uses = false;
    for _ in 0..4096 {
        if !decoder.can_decode() {
            return false;
        }
        let instruction = decoder.decode();
        if instruction.is_invalid() {
            return false;
        }
        uses |= patches::red_zone_operand(&instruction);
        match instruction.flow_control() {
            FlowControl::Next => {}
            FlowControl::Return => return uses,
            _ => return false,
        }
    }
    false
}
