//! Conservative function roots from all required metadata sources.

use std::collections::BTreeSet;

use crate::constants::{DT_FINI, SHN_UNDEF, STT_FUNC};
use crate::formats::address;
use crate::model::ElfImage;

pub fn discover(image: &ElfImage, data: &[u8]) -> Vec<u64> {
    let mut roots = strong_set(image);
    add_relocations(image, data, &mut roots);
    executable(image, roots)
}

/// Roots backed by function metadata rather than pointers that may address data in an RX segment.
pub fn strong(image: &ElfImage) -> Vec<u64> {
    executable(image, strong_set(image))
}

/// `strong`, with the stop routine (`DT_FINI`) of a module the title loads: it is called when the
/// title unloads the module, and need not be listed anywhere else. Nothing calls the others'.
pub fn lifted(image: &ElfImage, late: bool) -> Vec<u64> {
    let mut roots = strong_set(image);
    if late {
        let entries = image.dynamic.entries.iter();
        roots.extend(
            entries
                .filter(|entry| entry.0 == DT_FINI)
                .map(|entry| entry.1),
        );
    }
    executable(image, roots)
}

fn strong_set(image: &ElfImage) -> BTreeSet<u64> {
    let mut roots = BTreeSet::new();
    roots.insert(image.entry);
    roots.extend(image.dynamic.init_roots.iter().copied());
    roots.extend(image.eh_frame_roots.iter().copied());
    roots.extend(
        image
            .dynamic
            .symbols
            .iter()
            .filter(|symbol| symbol.kind == STT_FUNC && symbol.section != SHN_UNDEF)
            .map(|symbol| symbol.value),
    );
    roots
}

fn add_relocations(image: &ElfImage, data: &[u8], roots: &mut BTreeSet<u64>) {
    for relocation in &image.dynamic.relocations {
        if let Some(symbol) = image.dynamic.symbols.get(relocation.symbol as usize)
            && symbol.section != SHN_UNDEF
        {
            roots.insert(symbol.value);
        }
        if let Some(addend) = relocation.addend.filter(|value| *value >= 0) {
            roots.insert(addend as u64);
        }
        if let Ok(raw) =
            address::virtual_bytes(image, data, relocation.offset, 8, "relocation root")
        {
            let mut value = [0u8; 8];
            value.copy_from_slice(raw);
            roots.insert(u64::from_le_bytes(value));
        }
    }
}

/// Demand roots from relocations whose resolved target is executable guest code: the start
/// walkers call through data-resident function-pointer arrays (init/fini arrays and their
/// legacy lea-based forms) whose entries are exactly these relocations.
pub fn relocated_code_roots(image: &ElfImage) -> Vec<u64> {
    let mut roots = BTreeSet::new();
    for relocation in &image.dynamic.relocations {
        let symbol = image
            .dynamic
            .symbols
            .get(relocation.symbol as usize)
            .filter(|symbol| symbol.section != SHN_UNDEF)
            .map_or(0, |symbol| symbol.value);
        if let Some(target) = symbol
            .checked_add_signed(relocation.addend.unwrap_or(0))
            .filter(|target| image.executable_segment(*target).is_some())
        {
            roots.insert(target);
        }
    }
    roots.into_iter().collect()
}

pub fn legacy_init_roots(image: &ElfImage, data: &[u8]) -> Vec<u64> {
    let Some(init) = image.dynamic.init_roots.first().copied() else {
        return Vec::new();
    };
    let Some(bytes) = crate::formats::address::executable_bytes(image, data, init) else {
        return Vec::new();
    };
    let mut decoder = iced_x86::Decoder::with_ip(64, bytes, init, iced_x86::DecoderOptions::NONE);
    let table = decoder
        .iter()
        .take(64)
        .find(|instruction| {
            instruction.mnemonic() == iced_x86::Mnemonic::Lea
                && instruction.op0_register() == iced_x86::Register::R14
                && instruction.is_ip_rel_memory_operand()
        })
        .map(|instruction| instruction.ip_rel_memory_address());
    table.map_or_else(Vec::new, |end| reverse_pointer_table(image, data, end))
}

fn reverse_pointer_table(image: &ElfImage, data: &[u8], end: u64) -> Vec<u64> {
    let mut roots = Vec::new();
    for index in 0..4_096u64 {
        let Some(address) = end.checked_sub(index * 8) else {
            break;
        };
        let Ok(bytes) = address::virtual_bytes(image, data, address, 8, "legacy init array") else {
            break;
        };
        let mut value = [0; 8];
        value.copy_from_slice(bytes);
        let raw = u64::from_le_bytes(value);
        let target = relocated_pointer(image, address, raw).unwrap_or(raw);
        if target == u64::MAX {
            break;
        }
        if target != 0 && image.executable_segment(target).is_some() {
            roots.push(target);
        }
    }
    roots
}

fn relocated_pointer(image: &ElfImage, address: u64, raw: u64) -> Option<u64> {
    let relocation = image
        .dynamic
        .relocations
        .iter()
        .find(|relocation| relocation.offset == address)?;
    let symbol = image
        .dynamic
        .symbols
        .get(relocation.symbol as usize)
        .filter(|symbol| symbol.section != SHN_UNDEF)
        .map_or(0, |symbol| symbol.value);
    symbol.checked_add_signed(relocation.addend.unwrap_or(raw as i64))
}

fn executable(image: &ElfImage, roots: BTreeSet<u64>) -> Vec<u64> {
    roots
        .into_iter()
        .filter(|address| image.executable_segment(*address).is_some())
        .collect()
}
