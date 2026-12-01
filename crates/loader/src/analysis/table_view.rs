//! The decoded instructions of one function, with every way into each of them, as they stand
//! when the block queue runs dry.

use std::collections::{BTreeMap, BTreeSet};

use iced_x86::{Decoder, DecoderOptions, FlowControl, Instruction, Mnemonic, OpKind, Register};

use super::jump_tables::table_of;
use super::table_compare::writes;
use crate::constants::{JUMP_TABLE_HISTORY, JUMP_TABLE_PATHS};
use crate::formats::address;
use crate::model::{ElfImage, LiftTable};

pub enum Base {
    /// Every definition is a `lea` of this table.
    Table(u64),
    /// Two definitions load different tables: no one table is behind the jump.
    Several,
    /// There is no definition, or one is not a `lea` (a spilled base read back).
    Unknown,
}

pub struct View {
    pub instructions: Vec<Instruction>,
    /// The branches and table jumps into each address.
    sources: BTreeMap<u64, Vec<usize>>,
}

impl View {
    /// The instructions decoded in `[start, end)`, joined by their branches and by `tables`.
    pub fn new(
        (image, data): (&ElfImage, &[u8]),
        decoded: &BTreeMap<u64, usize>,
        (start, end): (u64, u64),
        tables: &BTreeMap<u64, LiftTable>,
    ) -> Self {
        let mut instructions = Vec::new();
        for (&at, &size) in decoded.range(start..end) {
            if let Some(code) = address::executable_bytes(image, data, at)
                && let Some(bytes) = code.get(..size)
            {
                instructions.push(Decoder::with_ip(64, bytes, at, DecoderOptions::NONE).decode());
            }
        }
        let mut sources = BTreeMap::<u64, Vec<usize>>::new();
        for (index, instruction) in instructions.iter().enumerate() {
            if matches!(
                instruction.flow_control(),
                FlowControl::ConditionalBranch | FlowControl::UnconditionalBranch
            ) {
                let target = instruction.near_branch_target();
                sources.entry(target).or_default().push(index);
            } else if let Some(table) = tables.get(&instruction.ip()) {
                for target in table.targets.iter().collect::<BTreeSet<_>>() {
                    sources.entry(*target).or_default().push(index);
                }
            }
        }
        Self {
            instructions,
            sources,
        }
    }

    pub fn index_of(&self, address: u64) -> Option<usize> {
        self.instructions
            .binary_search_by_key(&address, Instruction::ip)
            .ok()
    }

    /// The instructions that run right before `index`: the one that falls through first.
    pub fn before(&self, index: usize) -> Vec<usize> {
        let ip = self.instructions[index].ip();
        let mut before: Vec<usize> = (0..index)
            .rev()
            .take_while(|at| ip - self.instructions[*at].ip() <= 15)
            .find(|at| falls_through(&self.instructions[*at], ip))
            .into_iter()
            .collect();
        before.extend(self.sources.get(&ip).into_iter().flatten());
        before
    }

    /// Up to `length` instructions that always run before `index`, then `index` itself, oldest
    /// first: back while only one instruction leads in.
    pub fn straight(&self, index: usize, length: usize) -> Vec<usize> {
        let mut line = vec![index];
        while line.len() <= length
            && let [only] = self.before(line[line.len() - 1])[..]
            && !line.contains(&only)
        {
            line.push(only);
        }
        line.reverse();
        line
    }

    /// The paths of up to `JUMP_TABLE_HISTORY` instructions that lead to `index`, each ending
    /// with it, oldest first: the fall-through before the branches, at most `JUMP_TABLE_PATHS`.
    pub fn paths(&self, index: usize) -> Vec<Vec<Instruction>> {
        let mut paths = Vec::new();
        self.walk(&mut vec![index], &mut paths);
        paths
    }

    fn walk(&self, path: &mut Vec<usize>, paths: &mut Vec<Vec<Instruction>>) {
        if paths.len() >= JUMP_TABLE_PATHS {
            return;
        }
        let mut steps = self.before(path[path.len() - 1]);
        steps.retain(|step| !path.contains(step));
        if steps.is_empty() || path.len() > JUMP_TABLE_HISTORY {
            paths.push(path.iter().rev().map(|at| self.instructions[*at]).collect());
            return;
        }
        for step in steps {
            path.push(step);
            self.walk(path, paths);
            path.pop();
        }
    }

    /// What the definitions of `base` that reach `index` load, through register copies.
    pub fn base(&self, index: usize, base: Register) -> Base {
        let mut seen = BTreeSet::new();
        let before = |at: usize, register: Register| {
            let steps = self.before(at).into_iter();
            steps.map(move |step| (step, register))
        };
        let mut pending: Vec<(usize, Register)> = before(index, base).collect();
        let mut table = None;
        let mut unknown = false;
        while let Some((at, register)) = pending.pop() {
            if !seen.insert((at, register)) {
                continue;
            }
            let instruction = &self.instructions[at];
            if !writes(instruction, register) {
                pending.extend(before(at, register));
                continue;
            }
            // `lea rcx,[table]; mov rdx,rcx` (Burst Re:Newal libSceFios2 `0x14123fdc8`)
            if instruction.mnemonic() == Mnemonic::Mov
                && instruction.op0_register() == register
                && instruction.op1_kind() == OpKind::Register
                && instruction.op1_register().size() == 8
            {
                pending.extend(before(at, instruction.op1_register()));
                continue;
            }
            match table_of(instruction, register) {
                Some(loaded) if *table.get_or_insert(loaded) != loaded => return Base::Several,
                Some(_) => {}
                None => unknown = true,
            }
        }
        match table {
            Some(table) if !unknown => Base::Table(table),
            _ => Base::Unknown,
        }
    }
}

fn falls_through(instruction: &Instruction, ip: u64) -> bool {
    instruction.next_ip() == ip
        && !matches!(
            instruction.flow_control(),
            FlowControl::UnconditionalBranch
                | FlowControl::IndirectBranch
                | FlowControl::Return
                | FlowControl::Interrupt
                | FlowControl::Exception
        )
}
