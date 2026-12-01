//! Direct jumps and jump-table cases into another function's body. A lifted function is entered
//! only at its start, so a transfer whose target is decoded code owned by a different function
//! (or by none: past its owner's metadata bound) would dispatch to an address no function starts
//! at. Libc does this (Neptunia x Senran Kagura: a jump from `0x1420423df` into `0x142042442`,
//! the body of a copy routine), and so do switch cases the compiler moved to a cold part. Each
//! such target becomes a root of its own, which splits the function that held it there; the
//! split-off front ends by setting `rip` to the new root, so a fall-through still reaches it.
//! Repeated until no transfer crosses an owner.

use std::collections::{BTreeMap, BTreeSet};

use iced_x86::{Decoder, DecoderOptions, FlowControl};

use crate::formats::address;
use crate::model::{ElfImage, Error, LiftTable};

/// (source, target) of every decoded direct jump and conditional branch, and of every case of
/// the proven tables.
pub struct Jumps(Vec<(u64, u64)>);

impl Jumps {
    pub fn new(
        image: &ElfImage,
        data: &[u8],
        decoded: &BTreeMap<u64, usize>,
        tables: &BTreeMap<u64, LiftTable>,
    ) -> Result<Self, Error> {
        let mut jumps = Vec::new();
        for (&address, &size) in decoded {
            let bytes = address::virtual_bytes(image, data, address, size as u64, "instruction")?;
            if let Some(target) = direct_target(address, bytes) {
                jumps.push((address, target));
            }
        }
        for table in tables.values() {
            jumps.extend(table.targets.iter().map(|target| (table.jump, *target)));
        }
        Ok(Self(jumps))
    }

    /// The roots with every cross-owner target added.
    pub fn split(
        &self,
        image: &ElfImage,
        roots: &BTreeSet<u64>,
        decoded: &BTreeMap<u64, usize>,
    ) -> BTreeSet<u64> {
        let mut roots = roots.clone();
        loop {
            let bounds = super::bounds::function_bounds(image, &roots);
            let owner = |address: u64| {
                let root = roots.range(..=address).next_back().copied()?;
                let in_segment = image
                    .executable_segment(address)
                    .is_some_and(|segment| segment.address <= root);
                (in_segment && bounds.get(&root).is_some_and(|end| address < *end)).then_some(root)
            };
            let added: BTreeSet<u64> = self
                .0
                .iter()
                .filter(|(source, target)| {
                    decoded.contains_key(target)
                        && !roots.contains(target)
                        && owner(*source).is_some()
                        && owner(*source) != owner(*target)
                })
                .map(|(_, target)| *target)
                .collect();
            if added.is_empty() {
                return roots;
            }
            roots.extend(added);
        }
    }
}

/// The target of a direct jump or conditional branch.
pub fn direct_target(address: u64, bytes: &[u8]) -> Option<u64> {
    let instruction = Decoder::with_ip(64, bytes, address, DecoderOptions::NONE).decode();
    (matches!(
        instruction.flow_control(),
        FlowControl::UnconditionalBranch | FlowControl::ConditionalBranch
    ) && instruction.near_branch_target() != 0)
        .then(|| instruction.near_branch_target())
}
