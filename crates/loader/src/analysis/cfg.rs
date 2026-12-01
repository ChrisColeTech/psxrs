//! Bounded reachable-instruction and conservative control-flow discovery.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use iced_x86::{Decoder, DecoderOptions, FlowControl, Instruction};

use super::cfg_limits::add_target;
use super::patches;
use crate::constants::MAX_INSTRUCTIONS;
use crate::formats::address;
use crate::model::{Counts, ElfImage, Error, PatchCounts};

pub struct Analysis {
    pub counts: Counts,
    pub patches: PatchCounts,
    pub code_extents: BTreeMap<u64, usize>,
    pub functions: BTreeSet<u64>,
}
pub fn analyze(image: &ElfImage, data: &[u8], seeds: &[u64]) -> Result<Analysis, Error> {
    analyze_with_policy(image, data, seeds, true, true)
}
pub fn analyze_strong(image: &ElfImage, data: &[u8], seeds: &[u64]) -> Result<Analysis, Error> {
    analyze_with_policy(image, data, seeds, false, true)
}
pub fn analyze_function(image: &ElfImage, data: &[u8], root: u64) -> Result<Analysis, Error> {
    analyze_with_policy(image, data, &[root], false, false)
}
fn analyze_with_policy(
    image: &ElfImage,
    data: &[u8],
    seeds: &[u64],
    conservative_tables: bool,
    follow_calls: bool,
) -> Result<Analysis, Error> {
    let mut functions: BTreeSet<u64> = seeds.iter().copied().collect();
    let mut queued: BTreeSet<u64> = functions.clone();
    let mut blocks: VecDeque<u64> = seeds.iter().copied().collect();
    let mut histories = BTreeMap::<u64, Vec<Instruction>>::new();
    let mut decoded = BTreeMap::<u64, usize>::new();
    let mut counts = Counts::default();
    let mut patch_counts = PatchCounts::default();
    // Table jumps whose base was not on the path that reached them: looked at again, with
    // everything decoded so far, each time the queue runs dry.
    let mut waiting = Vec::new();
    while let Some(block) = blocks.pop_front().or_else(|| {
        let found = (&mut counts, &mut queued, &mut blocks, &mut histories);
        super::table_bases::retry(image, data, &decoded, &mut waiting, found);
        blocks.pop_front()
    }) {
        let mut history = histories.remove(&block).unwrap_or_default();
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
            history.push(instruction);
            if history.len() > crate::constants::JUMP_TABLE_HISTORY {
                history.remove(0);
            }
            let stop = visit_edges(
                image,
                data,
                &instruction,
                &mut counts,
                &mut functions,
                &mut queued,
                &mut blocks,
                &mut histories,
                (&history, &mut waiting),
                conservative_tables,
                follow_calls,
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
        .filter(|root| super::red_zone::is_leaf(image, data, **root))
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
    histories: &mut BTreeMap<u64, Vec<Instruction>>,
    (history, waiting): (&[Instruction], &mut Vec<Vec<Instruction>>),
    conservative_tables: bool,
    follow_calls: bool,
) -> Result<bool, Error> {
    match instruction.flow_control() {
        FlowControl::Call => {
            let target = instruction.near_branch_target();
            if follow_calls {
                add_target(image, target, blocks, queued, histories, &[]);
            }
            if image.executable_segment(target).is_some() {
                functions.insert(target);
                super::cfg_limits::check_functions(image, functions.len(), instruction.ip())?;
            }
            counts.direct_edges += 1;
            Ok(false)
        }
        FlowControl::ConditionalBranch => {
            // Both edges carry the path: a switch's bound (`cmp; jbe in_range`) may guard the
            // table on either side of its branch.
            add_target(
                image,
                instruction.near_branch_target(),
                blocks,
                queued,
                histories,
                history,
            );
            add_target(
                image,
                instruction.next_ip(),
                blocks,
                queued,
                histories,
                history,
            );
            counts.direct_edges += 2;
            Ok(true)
        }
        FlowControl::UnconditionalBranch => {
            add_target(
                image,
                instruction.near_branch_target(),
                blocks,
                queued,
                histories,
                &[],
            );
            counts.direct_edges += 1;
            Ok(true)
        }
        FlowControl::IndirectCall => {
            counts.indirect_calls += 1;
            Ok(false)
        }
        FlowControl::IndirectBranch => {
            counts.indirect_jumps += 1;
            if conservative_tables {
                super::jump_tables::conservative(image, data, instruction, counts, queued, blocks);
            } else {
                let found = (&mut *counts, &mut *queued, &mut *blocks, &mut *histories);
                if !super::jump_tables::proven(image, data, history, &|_| None, found) {
                    waiting.push(history.to_vec());
                }
            }
            Ok(true)
        }
        FlowControl::Return | FlowControl::Interrupt | FlowControl::Exception => Ok(true),
        _ => Ok(false),
    }
}
