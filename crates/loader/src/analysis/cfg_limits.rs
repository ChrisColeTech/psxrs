//! What code discovery has found so far, and its limits.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use iced_x86::Instruction;

use crate::constants::MAX_FUNCTIONS;
use crate::model::{Counts, ElfImage, Error, LiftTable};

pub fn check_functions(image: &ElfImage, count: usize, at: u64) -> Result<(), Error> {
    if count > MAX_FUNCTIONS {
        return Err(Error::new(
            &image.file,
            at,
            "function roots",
            "function limit exceeded",
        ));
    }
    Ok(())
}

/// The counts, every block ever queued, the block queue, the path each queued block starts
/// with, and the proven jump tables by their jump.
#[derive(Default)]
pub struct Discovery {
    pub counts: Counts,
    pub queued: BTreeSet<u64>,
    pub blocks: VecDeque<u64>,
    pub histories: BTreeMap<u64, Vec<Instruction>>,
    pub tables: BTreeMap<u64, LiftTable>,
    /// The addresses `lea reg, [rip + address]` loads anywhere in the decoded code: no table
    /// runs past the start of another.
    pub loaded: BTreeSet<u64>,
    /// The most entries a jump's table can have, from an earlier discovery (`overruns`).
    pub most: BTreeMap<u64, usize>,
}

/// The tables that run past the start of another one, by their jump, with the entries before
/// it. A compare may leave one value too many (GTA VI `0x143686eb1`: `cmp edi,4; ja out`, and 4
/// excluded by `sete`, `or` and `jne`), and the other table may be found after this one's
/// entries were read.
pub fn overruns(tables: &BTreeMap<u64, LiftTable>) -> BTreeMap<u64, usize> {
    let starts: BTreeSet<u64> = tables.values().map(|table| table.table).collect();
    tables
        .values()
        .filter_map(|table| {
            let end = table.table + table.targets.len() as u64 * table.entry_bytes;
            let next = starts.range(table.table + 1..end).next()?;
            let entries = (next - table.table) / table.entry_bytes;
            (entries > 0).then_some((table.jump, entries as usize))
        })
        .collect()
}

impl Discovery {
    /// Queues a block that was not queued before; it starts with the path that led to it.
    pub fn add_target(&mut self, image: &ElfImage, target: u64, history: &[Instruction]) {
        if image.executable_segment(target).is_some() && self.queued.insert(target) {
            if !history.is_empty() {
                self.histories.insert(target, history.to_vec());
            }
            self.blocks.push_back(target);
        }
    }

    /// Records a proven table and queues its targets. Each starts with the path that led to the
    /// jump, like the two edges of a conditional branch: an arm may index a second table with a
    /// selector copied before the first jump (`mov eax,esi; ...; jmp rbx` and, in the arm,
    /// `cmp esi,4; ja out; lea rsi,[table]; movsxd rax,[rsi+rax*4]`: Neptunia x SK
    /// `0x140787a1b` and `0x140787eb2`).
    pub fn add_table(&mut self, image: &ElfImage, mut table: LiftTable, history: &[Instruction]) {
        if let Some(most) = self.most.get(&table.jump) {
            table.targets.truncate(*most);
        }
        self.counts.jump_table_candidates += table.targets.len() as u64;
        for target in &table.targets {
            self.add_target(image, *target, history);
        }
        self.tables.insert(table.jump, table);
    }
}
