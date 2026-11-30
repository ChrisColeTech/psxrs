//! Conservative function roots from all required metadata sources.

use std::collections::BTreeMap;
use std::collections::BTreeSet;

use crate::constants::{SHN_UNDEF, STT_FUNC};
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

pub fn aligned_code_pointers(image: &ElfImage, data: &[u8]) -> Vec<u64> {
    let mut roots = BTreeSet::new();
    for segment in image
        .segments
        .iter()
        .filter(|segment| segment.kind == crate::constants::PT_LOAD)
    {
        let Ok(start) = usize::try_from(segment.offset) else {
            continue;
        };
        let Ok(size) = usize::try_from(segment.file_size) else {
            continue;
        };
        let Some(bytes) = data.get(start..start.saturating_add(size)) else {
            continue;
        };
        for value in bytes.as_chunks::<4>().0 {
            let mut pointer = [0; 4];
            pointer.copy_from_slice(value);
            let address = u32::from_le_bytes(pointer) as u64;
            if image.executable_segment(address).is_some() {
                roots.insert(address);
            }
        }
        for value in bytes.as_chunks::<8>().0 {
            let mut pointer = [0; 8];
            pointer.copy_from_slice(value);
            let address = u64::from_le_bytes(pointer);
            if image.executable_segment(address).is_some() {
                roots.insert(address);
            }
        }
        if segment.executable() {
            for (offset, opcode) in bytes.iter().copied().enumerate() {
                let (length, displacement) = match opcode {
                    0xe9 if offset + 5 <= bytes.len() => {
                        let mut value = [0; 4];
                        value.copy_from_slice(&bytes[offset + 1..offset + 5]);
                        (5usize, i32::from_le_bytes(value) as i64)
                    }
                    0xeb if offset + 2 <= bytes.len() => (2usize, bytes[offset + 1] as i8 as i64),
                    _ => continue,
                };
                let address = segment.address + offset as u64 + length as u64;
                if displacement.unsigned_abs() <= 0x1_0000
                    && bytes.get(offset + length) == Some(&0xc7)
                    && image.executable_segment(address).is_some()
                {
                    roots.insert(address);
                }
            }
        }
    }
    roots.into_iter().collect()
}

pub fn referenced_code(image: &ElfImage, data: &[u8], extents: &BTreeMap<u64, usize>) -> Vec<u64> {
    let mut roots = BTreeSet::new();
    for (&address, &size) in extents {
        let Ok(bytes) = address::virtual_bytes(image, data, address, size as u64, "code pointer")
        else {
            continue;
        };
        let mut decoder =
            iced_x86::Decoder::with_ip(64, bytes, address, iced_x86::DecoderOptions::NONE);
        let instruction = decoder.decode();
        if instruction.mnemonic() == iced_x86::Mnemonic::Lea
            && instruction.is_ip_rel_memory_operand()
        {
            let target = instruction.ip_rel_memory_address();
            if image.executable_segment(target).is_some() {
                roots.insert(target);
            }
        }
        if instruction.mnemonic() == iced_x86::Mnemonic::Jmp {
            let target = instruction.next_ip();
            if image.executable_segment(target).is_some() {
                roots.insert(target);
            }
        }
        for operand in 0..instruction.op_count() {
            if instruction.op_kind(operand) == iced_x86::OpKind::Immediate64 {
                let target = instruction.immediate64();
                if image.executable_segment(target).is_some() {
                    roots.insert(target);
                }
            }
        }
    }
    roots.into_iter().collect()
}

fn executable(image: &ElfImage, roots: BTreeSet<u64>) -> Vec<u64> {
    roots
        .into_iter()
        .filter(|address| image.executable_segment(*address).is_some())
        .collect()
}
