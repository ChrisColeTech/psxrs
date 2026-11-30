//! Direct jumps into another function's body. A lifted function is entered only at its start, so
//! a `jmp`/`jcc` whose target is decoded code owned by a different function (or by none: past
//! its owner's metadata bound) would dispatch to an address no function starts at. Libc does
//! this (Neptunia x Senran Kagura: a jump from `0x1420423df` into `0x142042442`, the body of a
//! copy routine). Each such target becomes a root of its own, which splits the function that
//! held it there; the split-off front ends by setting `rip` to the new root, so a fall-through
//! still reaches it. Repeated until no jump crosses an owner.

use std::collections::{BTreeMap, BTreeSet};

use iced_x86::{Decoder, DecoderOptions, FlowControl};

use crate::formats::address;
use crate::model::{ElfImage, Error};

/// The roots with every cross-owner jump target added.
pub fn split(
    image: &ElfImage,
    data: &[u8],
    roots: &BTreeSet<u64>,
    decoded: &BTreeMap<u64, usize>,
) -> Result<BTreeSet<u64>, Error> {
    let jumps = direct_jumps(image, data, decoded)?;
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
        let added: BTreeSet<u64> = jumps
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
            return Ok(roots);
        }
        roots.extend(added);
    }
}

/// (source, target) of every decoded direct jump and conditional branch.
fn direct_jumps(
    image: &ElfImage,
    data: &[u8],
    decoded: &BTreeMap<u64, usize>,
) -> Result<Vec<(u64, u64)>, Error> {
    let mut jumps = Vec::new();
    for (&address, &size) in decoded {
        let bytes = address::virtual_bytes(image, data, address, size as u64, "instruction")?;
        let instruction = Decoder::with_ip(64, bytes, address, DecoderOptions::NONE).decode();
        if matches!(
            instruction.flow_control(),
            FlowControl::UnconditionalBranch | FlowControl::ConditionalBranch
        ) && instruction.near_branch_target() != 0
        {
            jumps.push((address, instruction.near_branch_target()));
        }
    }
    Ok(jumps)
}
