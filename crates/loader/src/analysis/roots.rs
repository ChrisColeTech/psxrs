//! Conservative function roots from all required metadata sources.

use std::collections::BTreeSet;

use crate::constants::{SHN_UNDEF, STT_FUNC};
use crate::formats::address;
use crate::model::ElfImage;

pub fn discover(image: &ElfImage, data: &[u8]) -> Vec<u64> {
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
    roots
        .into_iter()
        .filter(|address| image.executable_segment(*address).is_some())
        .collect()
}
