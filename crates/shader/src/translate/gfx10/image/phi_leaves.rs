//! A sample whose T# or S# a lane's path chose. GTA VI's programs load a descriptor into the
//! same registers on several paths (`s_buffer_load_dwordx4 s[40:43], s[56:59], 0x400` on one,
//! `0x410` on another) and sample after they join: the registers then hold a `Select` of each
//! path's words under a condition the draw can't know (a lane's compare, a wave vote). Each
//! path's words are ones the draw works out, so the sample is translated **once per leaf** of
//! those selects, with the registers holding that leaf's words and the block's predicate
//! narrowed by the leaf's conditions: the destination registers are written under that
//! predicate (`write`), so after the last leaf each lane has the result of its own path.
//!
//! This is exact because a sample has no effect: every lane computes every leaf's sample, the
//! lane that took the path keeps its own. At most 4 leaves (both descriptors together); more,
//! or words that don't split the same way, keep the usual refusal.

use crate::constants::{IMAGE_DESCRIPTOR_DWORDS, SAMPLER_DESCRIPTOR_DWORDS};
use crate::model::{Error, Instruction, Operand, ShapedImage, ValueId, ValueKind};
use crate::translate::Translator;
use crate::translate::registers::Slot;

/// The most leaves a sample is translated for.
const MOST_LEAVES: usize = 4;
/// How many selects deep a word is split.
const DEPTH: usize = 4;

/// The conditions on the way to a leaf: a select's condition, and whether its true arm is taken.
type Path = Vec<(ValueId, bool)>;

/// One way through the selects of a descriptor: the path and the words that are there.
pub(super) struct Leaf {
    path: Path,
    /// The T#'s words and the S#'s, each when this leaf sets them.
    image: Option<Vec<ValueId>>,
    sampler: Option<Vec<ValueId>>,
}

impl Translator<'_> {
    /// The leaves of a word: its selects whose condition the draw can't know, split. `None`
    /// when there are too many, or a leaf's word is not one the draw works out.
    fn split_word(&self, id: ValueId) -> Option<Vec<(Path, ValueId)>> {
        let mut found = Vec::new();
        self.split_from(id, &mut Vec::new(), &mut found, DEPTH)?;
        found
            .iter()
            .all(|(_, word)| self.draw_known(*word))
            .then_some(found)
    }

    fn split_from(
        &self,
        id: ValueId,
        path: &mut Path,
        found: &mut Vec<(Path, ValueId)>,
        depth: usize,
    ) -> Option<()> {
        if found.len() > MOST_LEAVES {
            return None;
        }
        let kind = self.kind_of(id)?;
        match kind {
            ValueKind::Select {
                condition,
                if_true,
                if_false,
            } if !self.draw_known(*condition) => {
                let depth = depth.checked_sub(1)?;
                for (arm, taken) in [(*if_true, true), (*if_false, false)] {
                    path.push((*condition, taken));
                    self.split_from(arm, path, found, depth)?;
                    path.pop();
                }
            }
            _ => found.push((path.clone(), id)),
        }
        Some(())
    }

    /// The leaves of the `N` registers from `operand`, when they are selects of words the draw
    /// works out: `Ok(None)` when they already are such words (or draw-call words), `Err(())`
    /// when they can't be split.
    fn descriptor_leaves<const N: usize>(
        &mut self,
        instruction: &Instruction,
        operand: Operand,
    ) -> Result<Option<Vec<(Path, Vec<ValueId>)>>, ()> {
        // Not `descriptor`: it follows a select's written arm, which is right inside the block
        // that wrote it and wrong where paths have joined.
        let Ok(Some(words)) = self.built_values::<N>(instruction, operand) else {
            return Err(());
        };
        if words.iter().all(|word| self.draw_known(*word)) {
            return Ok(None);
        }
        let mut each = Vec::new();
        for word in words {
            each.push(self.split_word(word).ok_or(())?);
        }
        let paths = |split: &Vec<(Path, ValueId)>| -> Vec<Path> {
            split.iter().map(|(path, _)| path.clone()).collect()
        };
        if each.iter().any(|split| paths(split) != paths(&each[0])) {
            return Err(());
        }
        let leaves = (0..each[0].len()).map(|at| {
            let words = each.iter().map(|split| split[at].1).collect();
            (each[0][at].0.clone(), words)
        });
        Ok(Some(leaves.collect()))
    }

    /// The leaves of a sample's T# and S#, when either is a select of words the draw works
    /// out (at most `MOST_LEAVES` together). `None` leaves the usual rules.
    pub(super) fn phi_leaves(
        &mut self,
        instruction: &Instruction,
    ) -> Result<Option<Vec<Leaf>>, Error> {
        let image =
            self.descriptor_leaves::<IMAGE_DESCRIPTOR_DWORDS>(instruction, instruction.sources[0]);
        let sampler = self
            .descriptor_leaves::<SAMPLER_DESCRIPTOR_DWORDS>(instruction, instruction.sources[1]);
        let (Ok(image), Ok(sampler)) = (image, sampler) else {
            return Ok(None);
        };
        let leaves: Vec<Leaf> = match (image, sampler) {
            (None, None) => return Ok(None),
            (Some(images), None) => images
                .into_iter()
                .map(|(path, words)| Leaf {
                    path,
                    image: Some(words),
                    sampler: None,
                })
                .collect(),
            (None, Some(samplers)) => samplers
                .into_iter()
                .map(|(path, words)| Leaf {
                    path,
                    image: None,
                    sampler: Some(words),
                })
                .collect(),
            (Some(images), Some(samplers)) => {
                let mut both = Vec::new();
                for (path, words) in &images {
                    for (more, others) in &samplers {
                        let joined = [path.clone(), more.clone()].concat();
                        both.push(Leaf {
                            path: joined,
                            image: Some(words.clone()),
                            sampler: Some(others.clone()),
                        });
                    }
                }
                both
            }
        };
        Ok((leaves.len() <= MOST_LEAVES).then_some(leaves))
    }

    /// Sets the registers from `operand` to `words`, and gives what they held.
    fn lend(&mut self, operand: Operand, words: &[ValueId]) -> Vec<(Operand, Slot)> {
        let mut held = Vec::new();
        let Operand::Sgpr(base) = operand else {
            return held;
        };
        for (index, word) in (0u8..).zip(words) {
            let register = Operand::Sgpr(base.saturating_add(index));
            if let Some(slot) = self.registers.slot(register) {
                held.push((register, std::mem::replace(slot, Slot::Value(*word))));
            }
        }
        held
    }

    /// The sample translated once for each leaf (the module's doc).
    pub(super) fn phi_sample(
        &mut self,
        instruction: &Instruction,
        control: ShapedImage,
        leaves: Vec<Leaf>,
    ) -> Result<(), Error> {
        let block = self.active;
        for leaf in leaves {
            let mut held = Vec::new();
            for (operand, words) in [
                (instruction.sources[0], &leaf.image),
                (instruction.sources[1], &leaf.sampler),
            ] {
                if let Some(words) = words {
                    held.extend(self.lend(operand, words));
                }
            }
            let mut here = block;
            for (condition, taken) in &leaf.path {
                let condition = match taken {
                    true => *condition,
                    false => self.not(*condition)?,
                };
                here = self.and(here, condition)?;
            }
            self.active = here;
            let done = self.shaped_image(instruction, control);
            self.active = block;
            for (register, slot) in held {
                if let Some(now) = self.registers.slot(register) {
                    *now = slot;
                }
            }
            done?;
        }
        Ok(())
    }
}
