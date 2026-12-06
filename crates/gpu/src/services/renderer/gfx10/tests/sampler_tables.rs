#![allow(clippy::expect_used)]

//! A bindless table of S#s, bound as one array of samplers (`sampler_table`): every whole S#
//! in its memory, then a sampler of zeros. With no device.

use ash::vk;
use os::{GuestAccess, RegistryError};

use super::super::super::modules::Modules;
use super::super::Guest;
use super::{sampler_table, table_bound};
use crate::model::gfx10::surfaces::Rendered;
use crate::services::renderer::request::{Bound, SamplerSpec, TextureKey};
use shader::ImageShape;

const TABLE: u64 = 0x1000;

/// Memory from 0.
struct Memory(Vec<u8>);

impl GuestAccess for Memory {
    fn read(&self, address: u64, bytes: &mut [u8]) -> Result<(), RegistryError> {
        let start = address as usize;
        let found = self.0.get(start..start + bytes.len());
        let unmapped = || RegistryError::new("test", "memory", format!("{address:#x}"));
        bytes.copy_from_slice(found.ok_or_else(unmapped)?);
        Ok(())
    }

    fn write(&self, _: u64, _: &[u8]) -> Result<(), RegistryError> {
        unreachable!("a binding writes nothing")
    }
}

/// A raw V# of `bytes` at `TABLE`: 32-bit float format (77), the identity selects.
fn table(bytes: u32) -> [u32; 4] {
    [TABLE as u32, 0, bytes, 0x3004_dfac]
}

/// The samplers bound for a table of `bytes` over memory holding these S#s.
fn bound(entries: &[[u32; 4]], bytes: u32) -> Result<Vec<SamplerSpec>, String> {
    let mut memory = vec![0; TABLE as usize];
    memory.extend(entries.iter().flatten().flat_map(|word| word.to_le_bytes()));
    memory.resize(memory.len() + 64, 0);
    let (memory, rendered, modules) = (Memory(memory), Rendered::default(), Modules::default());
    let textures = |_: &TextureKey| None;
    let guest = Guest {
        rendered: &rendered,
        memory: &memory,
        modules: &modules,
        textures: &textures,
    };
    match sampler_table(guest.with(&[]), table(bytes)) {
        Ok(Bound::Samplers(samplers)) => Ok(samplers),
        Ok(_) => Err("not an array of samplers".to_owned()),
        Err(error) => Err(error.to_string()),
    }
}

/// Two whole S#s and half of a third: the two, then a sampler of zeros, which is what an S# of
/// zeros makes. The second clamps x another way (word 0 bits 0-2).
#[test]
fn every_whole_s_sharp_then_one_of_zeros() {
    let samplers = bound(&[[0; 4], [1, 0, 0, 0], [1, 0, 0, 0]], 40).expect("bound");
    assert_eq!(samplers.len(), 3);
    let zeros = samplers[0].address;
    assert_ne!(samplers[1].address, zeros, "the second's clamp");
    assert_eq!(samplers[2].address, zeros, "the sampler of zeros");
    assert_eq!(samplers[1].address[1], zeros[1]);
    let empty = bound(&[], 0).expect("an empty table");
    assert_eq!(empty.len(), 1, "only the sampler of zeros");
    let _: vk::SamplerAddressMode = empty[0].address[0];
}

/// GTA VI's o3 draw binds a table of 131,072 T#s; one past the limit is refused with how many
/// of its T#s aren't zeros and how many of those differ.
#[test]
fn a_table_of_t_sharps_past_the_limit_is_refused_with_those_in_use() {
    let entries = crate::constants::gfx10_draw::TABLE_ENTRIES_LIMIT as usize + 1;
    let mut memory = vec![0; TABLE as usize + entries * 32];
    for (entry, first) in [(3, 1u8), (9, 1), (entries - 1, 2)] {
        memory[TABLE as usize + entry * 32] = first;
    }
    let (memory, rendered, modules) = (Memory(memory), Rendered::default(), Modules::default());
    let textures = |_: &TextureKey| None;
    let guest = Guest {
        rendered: &rendered,
        memory: &memory,
        modules: &modules,
        textures: &textures,
    };
    let bytes = (entries * 32) as u32;
    let refused = table_bound(guest.with(&[]), table(bytes), ImageShape::Plane);
    let error = refused.err().expect("past the limit").to_string();
    // Their words are no image, so no surface is sized.
    let named = format!("{entries} T#s at 0x1000 (3 not zeros, 2 different, 0 surfaces");
    assert!(error.contains(&named), "{error}");
    assert!(error.contains("2 not sized), past 16384"), "{error}");
}

/// An S# with a field no rule takes is refused by name, with its entry.
#[test]
fn an_s_sharp_with_other_fields_is_refused_with_its_entry() {
    let error = bound(&[[0; 4], [0, 0, 0, 1]], 32).err().expect("refused");
    assert!(
        error.contains("entry 1 of the S# table at 0x1000"),
        "{error}"
    );
}
