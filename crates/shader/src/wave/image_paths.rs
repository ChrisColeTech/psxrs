//! Where a wave-model program's SGPRs come from (`images.rs`), by reaching definitions over
//! the program's own control flow. A register word read by an instruction has a path into the
//! dispatch's data when every way to the instruction leaves it the same: unwritten since the
//! start (user data), or written by one instruction, an `s_load_dword*` at a constant offset
//! behind a pointer whose path is known there, or an `s_mov` of a register whose path is
//! known there. Programs reuse registers, so one written again later is still named where
//! the earlier value is the one that reaches.

use super::facts::Facts;
use super::facts_uses::{defs, word};
use crate::constants::wave::REG_WORDS;
use crate::model::{Class, Instruction, Operand, WordPath};

/// How long a chain of moves and loads a path may follow.
const MOST_STEPS: u32 = 16;

/// What reaches a register word before an instruction.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Reach {
    /// No way leads here yet.
    Nothing,
    /// Unwritten since the program's start.
    Start,
    /// Written by this instruction on every way here.
    At(usize),
    /// Written differently on different ways.
    Many,
}

fn join(left: Reach, right: Reach) -> Reach {
    match (left, right) {
        (Reach::Nothing, it) | (it, Reach::Nothing) => it,
        (left, right) if left == right => left,
        _ => Reach::Many,
    }
}

/// The paths of the program's SGPRs.
pub(super) struct Paths<'a> {
    instructions: &'a [Instruction],
    names: &'a [String],
    user_sgprs: u32,
    /// Before each instruction, what reaches each register word.
    reaching: Vec<Vec<Reach>>,
}

impl<'a> Paths<'a> {
    pub fn of(instructions: &'a [Instruction], facts: &'a Facts, user_sgprs: u32) -> Self {
        let count = instructions.len();
        let writes: Vec<u128> = (instructions.iter().enumerate())
            .map(|(at, it)| defs((it, facts.names[at].as_str(), facts.vop3[at])))
            .collect();
        let mut reaching = vec![vec![Reach::Nothing; REG_WORDS]; count];
        if let Some(first) = reaching.first_mut() {
            first.fill(Reach::Start);
        }
        let mut queued: Vec<bool> = (0..count).map(|at| at == 0).collect();
        let mut queue: Vec<usize> = if count > 0 { vec![0] } else { Vec::new() };
        while let Some(at) = queue.pop() {
            queued[at] = false;
            let mut out = reaching[at].clone();
            for (register, reach) in out.iter_mut().enumerate() {
                if writes[at] >> register & 1 != 0 {
                    *reach = Reach::At(at);
                }
            }
            for &next in &facts.next[at] {
                let mut changed = false;
                for (register, reach) in out.iter().enumerate() {
                    let joined = join(reaching[next][register], *reach);
                    changed |= joined != reaching[next][register];
                    reaching[next][register] = joined;
                }
                if changed && !queued[next] {
                    queued[next] = true;
                    queue.push(next);
                }
            }
        }
        Self {
            instructions,
            names: &facts.names,
            user_sgprs,
            reaching,
        }
    }

    /// The path of register word `register` as instruction `at` reads it, when it holds one
    /// word of the dispatch's data on every way there.
    fn path(&self, register: u32, at: usize, steps: u32) -> Option<WordPath> {
        if steps > MOST_STEPS {
            return None;
        }
        match *self.reaching.get(at)?.get(register as usize)? {
            Reach::Start => {
                (register < self.user_sgprs).then(|| WordPath::user_data(register as u8))
            }
            Reach::At(writer) => self.written(writer, register, steps + 1),
            Reach::Nothing | Reach::Many => None,
        }
    }

    fn written(&self, at: usize, register: u32, steps: u32) -> Option<WordPath> {
        let instruction = &self.instructions[at];
        let name = self.names[at].as_str();
        let index = register.checked_sub(word(instruction.destination)?)?;
        match (instruction.class, instruction.sources[1]) {
            (Class::Smrd, Operand::Constant(dwords)) if name.starts_with("s_load_dword") => {
                let base = word(instruction.sources[0])?;
                let pointer = self.path(base, at, steps)?;
                let high = self.path(base + 1, at, steps)?;
                (Some(high) == pointer.offset(1)).then(|| pointer.behind(dwords + index))
            }
            (Class::Sop1, _) if name == "s_mov_b32" || name == "s_mov_b64" => {
                self.path(word(instruction.sources[0])? + index, at, steps)
            }
            _ => None,
        }
    }

    /// Where the `dwords` words from SGPR `operand` are as instruction `at` reads them, when
    /// they are consecutive words of the dispatch's data.
    pub fn descriptor(&self, operand: Operand, dwords: usize, at: usize) -> Option<WordPath> {
        let first = word(operand).filter(|_| matches!(operand, Operand::Sgpr(_)))?;
        let path = self.path(first, at, 0)?;
        let follows = |index: u32| self.path(first + index, at, 0) == path.offset(index);
        (1..dwords as u32).all(follows).then_some(path)
    }
}
