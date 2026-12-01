//! Bounded reachable-instruction and conservative control-flow discovery.

use std::collections::{BTreeMap, BTreeSet};

use iced_x86::{Decoder, DecoderOptions, FlowControl, Instruction};

use super::cfg_limits::Discovery;
use super::patches;
use crate::constants::MAX_INSTRUCTIONS;
use crate::formats::address;
use crate::model::{Counts, ElfImage, Error, LiftTable, PatchCounts};

pub struct Analysis {
    pub counts: Counts,
    pub patches: PatchCounts,
    pub code_extents: BTreeMap<u64, usize>,
    pub functions: BTreeSet<u64>,
    /// The proven jump tables by their jump; none under the conservative policy.
    pub tables: BTreeMap<u64, LiftTable>,
    pub code_end: Option<u64>, // without what only landing pads reach: the strong policy
}

#[derive(Clone, Copy)]
struct Policy {
    conservative_tables: bool,
    follow_calls: bool,
}

pub fn analyze(image: &ElfImage, data: &[u8], seeds: &[u64]) -> Result<Analysis, Error> {
    analyze_with_policy(image, data, seeds, (true, true))
}
pub fn analyze_strong(image: &ElfImage, data: &[u8], seeds: &[u64]) -> Result<Analysis, Error> {
    analyze_with_policy(image, data, seeds, (false, true))
}
pub fn analyze_function(image: &ElfImage, data: &[u8], root: u64) -> Result<Analysis, Error> {
    analyze_with_policy(image, data, &[root], (false, false))
}
fn analyze_with_policy(
    image: &ElfImage,
    data: &[u8],
    seeds: &[u64],
    (conservative_tables, follow_calls): (bool, bool),
) -> Result<Analysis, Error> {
    let policy = Policy {
        conservative_tables,
        follow_calls,
    };
    let mut most = BTreeMap::new();
    loop {
        // The code behind an entry that is not one is already decoded: start again without it.
        let analysis = discover(image, data, seeds, policy, &most)?;
        let overruns = super::cfg_limits::overruns(&analysis.tables);
        if overruns.is_empty() {
            return Ok(analysis);
        }
        most.extend(overruns);
    }
}

fn discover(
    image: &ElfImage,
    data: &[u8],
    seeds: &[u64],
    policy: Policy,
    most: &BTreeMap<u64, usize>,
) -> Result<Analysis, Error> {
    let mut functions: BTreeSet<u64> = seeds.iter().copied().collect();
    let mut found = Discovery::start(seeds, most);
    let mut decoded = BTreeMap::<u64, usize>::new();
    let mut patch_counts = PatchCounts::default();
    // Table jumps the path that reached them does not prove: looked at again, with everything
    // decoded so far, each time the queue runs dry.
    let mut waiting = BTreeMap::new();
    while let Some(block) = found.blocks.pop_front().or_else(|| {
        let code = (image, data);
        super::table_bases::retry(code, &decoded, &functions, &mut waiting, &mut found);
        if policy.follow_calls && !policy.conservative_tables {
            found.start_landing_pads(image, &decoded);
        }
        found.blocks.pop_front()
    }) {
        let mut history = found.histories.remove(&block).unwrap_or_default();
        let Some(code) = address::executable_bytes(image, data, block) else {
            continue;
        };
        let mut decoder = Decoder::with_ip(64, code, block, DecoderOptions::NONE);
        while decoder.can_decode() {
            let instruction = decoder.decode();
            if instruction.is_invalid() || decoded.contains_key(&instruction.ip()) {
                break;
            }
            if found.counts.instructions >= MAX_INSTRUCTIONS {
                return Err(Error::new(
                    &image.file,
                    instruction.ip(),
                    "instruction census",
                    "instruction limit exceeded",
                ));
            }
            decoded.insert(instruction.ip(), instruction.len());
            found.counts.instructions += 1;
            found.counts.decoded_bytes += instruction.len() as u64;
            patches::count(&instruction, &mut patch_counts);
            found
                .loaded
                .extend(super::table_extent::loaded_address(&instruction));
            history.push(instruction);
            if history.len() > crate::constants::JUMP_TABLE_HISTORY {
                history.remove(0);
            }
            if instruction.flow_control() == FlowControl::IndirectBranch {
                found.counts.indirect_jumps += 1;
                if policy.conservative_tables {
                    super::jump_tables::conservative(image, data, &instruction, &mut found);
                } else if let Some(table) = super::jump_tables::proven(image, data, &history) {
                    found.add_table(image, table, &history);
                } else if super::jump_tables::may_be_table(&history) {
                    waiting.insert(instruction.ip(), history);
                }
                break;
            }
            if visit_edges(
                image,
                &instruction,
                &history,
                &mut functions,
                &mut found,
                policy,
            )? {
                break;
            }
        }
    }
    found.counts.functions = functions.len() as u64;
    let executable_bytes: u64 = image
        .segments
        .iter()
        .filter(|segment| segment.executable())
        .map(|segment| segment.file_size)
        .sum();
    found.counts.unknown_executable_bytes =
        executable_bytes.saturating_sub(found.counts.decoded_bytes);
    patch_counts.red_zone_leaves = functions
        .iter()
        .filter(|root| super::red_zone::is_leaf(image, data, **root))
        .count() as u64;
    Ok(Analysis {
        counts: found.counts,
        patches: patch_counts,
        code_extents: decoded,
        functions,
        tables: found.tables,
        code_end: found.code_end,
    })
}

/// Queues where a direct transfer goes; true when the block ends here.
fn visit_edges(
    image: &ElfImage,
    instruction: &Instruction,
    history: &[Instruction],
    functions: &mut BTreeSet<u64>,
    found: &mut Discovery,
    policy: Policy,
) -> Result<bool, Error> {
    match instruction.flow_control() {
        FlowControl::Call => {
            let target = instruction.near_branch_target();
            if policy.follow_calls {
                found.add_target(image, target, &[]);
            }
            if image.executable_segment(target).is_some() {
                functions.insert(target);
                super::cfg_limits::check_functions(image, functions.len(), instruction.ip())?;
            }
            found.counts.direct_edges += 1;
            Ok(false)
        }
        FlowControl::ConditionalBranch => {
            // Both edges carry the path: a switch's bound (`cmp; jbe in_range`) may guard the
            // table on either side of its branch.
            found.add_target(image, instruction.near_branch_target(), history);
            found.add_target(image, instruction.next_ip(), history);
            found.counts.direct_edges += 2;
            Ok(true)
        }
        FlowControl::UnconditionalBranch => {
            found.add_target(image, instruction.near_branch_target(), &[]);
            found.counts.direct_edges += 1;
            Ok(true)
        }
        FlowControl::IndirectCall => {
            found.counts.indirect_calls += 1;
            Ok(false)
        }
        FlowControl::Return | FlowControl::Interrupt | FlowControl::Exception => Ok(true),
        _ => Ok(false),
    }
}
