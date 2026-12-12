//! The GPU's register file: one word per register, addressed as the register-set packets
//! address them. A clear-state packet puts the context block back to its defaults
//! (`data/context_defaults.tsv`); the other blocks keep what was written.

use super::Error;
use crate::constants::registers::{CONTEXT_BLOCK, CONTEXT_BLOCK_WORDS, COUNT};

const DEFAULTS: &str = include_str!("../../data/context_defaults.tsv");

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Registers {
    words: Vec<u32>,
}

impl Registers {
    /// Every register 0, the context block at its defaults.
    pub fn new() -> Result<Self, Error> {
        let mut registers = Self {
            words: vec![0; COUNT],
        };
        registers.clear_context()?;
        Ok(registers)
    }

    /// Every register, in order, as a draw's record keeps them (`formats/draw_record.rs`).
    pub fn words(&self) -> &[u32] {
        &self.words
    }

    /// The file a record kept, whole: any other length is refused.
    pub fn from_words(words: &[u32]) -> Result<Self, Error> {
        if words.len() != COUNT {
            let text = format!("{} registers, the file has {COUNT}", words.len());
            return Err(Error::Request(text));
        }
        Ok(Self {
            words: words.to_vec(),
        })
    }

    /// The register's value; a register outside the file reads 0.
    pub fn get(&self, register: u32) -> u32 {
        self.words.get(register as usize).copied().unwrap_or(0)
    }

    /// `count` consecutive registers from `first`.
    pub fn run(&self, first: u32, count: usize) -> Vec<u32> {
        (0..count as u32)
            .map(|index| self.get(first + index))
            .collect()
    }

    /// Writes consecutive registers from `first`; `None` when the run leaves the file.
    pub fn write(&mut self, first: u32, values: &[u32]) -> Option<()> {
        let start = first as usize;
        self.words
            .get_mut(start..start.checked_add(values.len())?)?
            .copy_from_slice(values);
        Some(())
    }

    /// The context block as a clear-state packet leaves it.
    pub fn clear_context(&mut self) -> Result<(), Error> {
        let block = CONTEXT_BLOCK as usize;
        self.words[block..block + CONTEXT_BLOCK_WORDS].fill(0);
        let table = |reason: String| Error::Request(format!("context_defaults.tsv: {reason}"));
        for row in DEFAULTS.lines().filter(|row| !row.starts_with('#')) {
            let Some((offset, values)) = row.split_once('\t') else {
                continue;
            };
            let offset =
                u32::from_str_radix(offset, 16).map_err(|error| table(error.to_string()))?;
            let values = values
                .split_ascii_whitespace()
                .map(|value| u32::from_str_radix(value, 16))
                .collect::<Result<Vec<_>, _>>()
                .map_err(|error| table(error.to_string()))?;
            self.write(CONTEXT_BLOCK + offset, &values)
                .ok_or_else(|| table(format!("row {offset:#x} leaves the block")))?;
        }
        Ok(())
    }
}
