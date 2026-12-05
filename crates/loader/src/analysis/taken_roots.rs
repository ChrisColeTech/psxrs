//! Demand roots from code whose address the code takes: a `lea reg, [rip + target]` among the
//! decoded instructions whose target is in an executable segment and is no decoded
//! instruction. Such a function has no unwind record and no symbol, and is reached only through
//! the pointer: GTA VI's `0x14440cbd0` (vector kernels between `0x144409080` and `0x14440d120`,
//! taken at `0x141cc1f12` and called at `0x141cc282a`) stopped its first run. A target that is
//! data inside the segment decodes as a demand function that stops by name only if reached.

use std::collections::{BTreeMap, BTreeSet};

use crate::formats::address;
use crate::model::ElfImage;

pub fn taken_code_roots(image: &ElfImage, data: &[u8], code: &BTreeMap<u64, usize>) -> Vec<u64> {
    let mut roots = BTreeSet::new();
    for (&address, &size) in code {
        let Some(bytes) = address::executable_bytes(image, data, address) else {
            continue;
        };
        let Some(bytes) = bytes.get(..size) else {
            continue;
        };
        // `lea` with a RIP-relative operand: REX.W, 0x8d, ModRM mod 00 and r/m 101.
        let lea =
            matches!(bytes, [rex, 0x8d, modrm, ..] if rex & 0xf8 == 0x48 && modrm & 0xc7 == 5);
        if !lea {
            continue;
        }
        let mut decoder =
            iced_x86::Decoder::with_ip(64, bytes, address, iced_x86::DecoderOptions::NONE);
        let instruction = decoder.decode();
        if instruction.mnemonic() != iced_x86::Mnemonic::Lea
            || !instruction.is_ip_rel_memory_operand()
        {
            continue;
        }
        let target = instruction.ip_rel_memory_address();
        if image.executable_segment(target).is_some() && !code.contains_key(&target) {
            roots.insert(target);
        }
    }
    roots.into_iter().collect()
}

#[cfg(test)]
#[path = "tests/taken_roots.rs"]
mod tests;
