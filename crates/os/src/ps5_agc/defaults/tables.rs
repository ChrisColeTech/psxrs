//! One set of `data/agc_defaults_13.tsv`, and its bytes as a register-defaults object.

use crate::RegistryError;

const DATA: &str = include_str!("../../../data/agc_defaults_13.tsv");
const FILE: &str = "agc_defaults_13.tsv";
const HEADER: u64 = 0x40;

#[derive(Default)]
pub(super) struct Defaults {
    registers: [Vec<[u32; 2]>; 4],
    /// Where each group starts, in registers.
    groups: [Vec<u32>; 4],
    types: Vec<[u32; 2]>,
}

fn bad(line: usize, text: &str) -> RegistryError {
    RegistryError::new(FILE, format!("line {}", line + 1), text)
}

fn hex(text: &str) -> Option<u32> {
    u32::from_str_radix(text, 16).ok()
}

/// `first[-last][:value]`: the numbers it names, each with its value.
fn entry(text: &str) -> Option<(std::ops::RangeInclusive<u32>, Option<u32>)> {
    let (numbers, value) = match text.split_once(':') {
        Some((numbers, value)) => (numbers, Some(hex(value)?)),
        None => (text, None),
    };
    let (first, last) = numbers.split_once('-').unwrap_or((numbers, numbers));
    Some((hex(first)?..=hex(last)?, value))
}

impl Defaults {
    pub(super) fn read(set: &str) -> Result<Self, RegistryError> {
        let mut defaults = Self::default();
        for (number, line) in DATA.lines().enumerate() {
            if line.starts_with('#') {
                continue;
            }
            let fields: Vec<&str> = line.split('\t').collect();
            let [which, row, entries] = fields[..] else {
                return Err(bad(number, "not three fields"));
            };
            if which == set {
                for text in entries.split(' ') {
                    let added = entry(text).and_then(|(all, value)| defaults.add(row, all, value));
                    added.ok_or_else(|| bad(number, text))?;
                }
            }
        }
        for (registers, groups) in defaults.registers.iter().zip(&defaults.groups) {
            let inside = groups
                .iter()
                .all(|start| (*start as usize) < registers.len());
            if !inside || registers.is_empty() != groups.is_empty() {
                return Err(RegistryError::new(FILE, set, "a group outside its table"));
            }
        }
        if defaults.types.is_empty() {
            return Err(RegistryError::new(FILE, set, "no types"));
        }
        Ok(defaults)
    }

    fn add(
        &mut self,
        row: &str,
        numbers: std::ops::RangeInclusive<u32>,
        value: Option<u32>,
    ) -> Option<()> {
        if row == "types" {
            let value = value?;
            self.types.extend(numbers.map(|key| [key, value]));
            return Some(());
        }
        let (name, table) = row.split_at_checked(row.len().checked_sub(1)?)?;
        let table: usize = table.parse().ok()?;
        match (name, value) {
            ("registers", Some(value)) => self
                .registers
                .get_mut(table)?
                .extend(numbers.map(|register| [register, value])),
            ("groups", None) => self.groups.get_mut(table)?.extend(numbers),
            _ => return None,
        }
        Some(())
    }

    /// Where the registers and the types start in the object, and its size.
    fn layout(&self) -> [u64; 3] {
        let size = |all: usize, each: usize| (all * each) as u64;
        let registers = HEADER + size(self.groups.iter().map(Vec::len).sum(), 8);
        let types = registers + size(self.registers.iter().map(Vec::len).sum(), 8);
        [registers, types, types + size(self.types.len(), 12)]
    }

    pub(super) fn bytes(&self) -> u64 {
        self.layout()[2]
    }

    /// The object's bytes for a copy at `base`.
    pub(super) fn at(&self, base: u64) -> Vec<u8> {
        let [mut registers, types, _] = self.layout();
        let mut groups = HEADER;
        let mut pointers = Vec::new();
        let mut counts = Vec::new();
        let mut targets = Vec::new();
        for (table, starts) in self.registers.iter().zip(&self.groups) {
            pointers.push(if starts.is_empty() { 0 } else { base + groups });
            counts.push(table.len() as u32);
            targets.extend(
                starts
                    .iter()
                    .map(|start| base + registers + u64::from(*start) * 8),
            );
            groups += starts.len() as u64 * 8;
            registers += table.len() as u64 * 8;
        }
        let mut bytes = Vec::new();
        let wide = |bytes: &mut Vec<u8>, values: &[u64]| {
            bytes.extend(values.iter().flat_map(|value| value.to_le_bytes()));
        };
        let words = |bytes: &mut Vec<u8>, values: &[u32]| {
            bytes.extend(values.iter().flat_map(|value| value.to_le_bytes()));
        };
        wide(&mut bytes, &pointers);
        words(&mut bytes, &counts);
        wide(&mut bytes, &[base + types]);
        words(&mut bytes, &[self.types.len() as u32, 0]);
        wide(&mut bytes, &targets);
        words(&mut bytes, self.registers.concat().as_flattened());
        for [key, word] in &self.types {
            words(&mut bytes, &[*key, *word, 0]);
        }
        bytes
    }
}
