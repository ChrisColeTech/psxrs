#![allow(clippy::expect_used, clippy::panic)]

//! Bindless tables as kept tables (`table_bound`, `sampler_table`): what a first use brings.
//! With no device.

use os::{GuestAccess, RegistryError};

use super::super::super::modules::Modules;
use super::super::Guest;
use super::{sampler_table, table_bound};
use crate::model::gfx10::surfaces::Rendered;
use crate::services::platform::TableImageIndex;
use crate::services::renderer::kept_tables::KeptTables;
use crate::services::renderer::request::{Bound, TableEntry, TableKind, TableUse, TextureKey};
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

/// The first use of a table of `bytes` over memory holding these entries' words.
fn first_use(entries: &[u32], bytes: u32, images: bool) -> Result<TableUse, String> {
    let mut memory = vec![0; TABLE as usize];
    memory.extend(entries.iter().flat_map(|word| word.to_le_bytes()));
    memory.resize(memory.len() + 64, 0);
    let (memory, rendered, modules) = (Memory(memory), Rendered::default(), Modules::default());
    let (tables, table_images) = (KeptTables::default(), TableImageIndex::default());
    let textures = |_: &TextureKey| None;
    let guest = Guest {
        rendered: &rendered,
        memory: &memory,
        modules: &modules,
        textures: &textures,
        tables: &tables,
        table_images: &table_images,
    };
    let bound = match images {
        true => table_bound(guest.with(&[]), table(bytes), ImageShape::Plane),
        false => sampler_table(guest.with(&[]), table(bytes)),
    };
    match bound {
        Ok(Bound::Table(used)) => Ok(used),
        Ok(_) => Err("not a kept table".to_owned()),
        Err(error) => Err(error.to_string()),
    }
}

/// Two whole S#s and half of a third: both, then the sampler of zeros past them, which is
/// what an S# of zeros makes. The second clamps x another way (word 0 bits 0-2).
#[test]
fn every_whole_s_sharp_then_one_of_zeros() {
    let used = first_use(&[0, 0, 0, 0, 1, 0, 0, 0, 1, 0], 40, false).expect("bound");
    assert_eq!((used.key.entries, used.key.kind), (2, TableKind::Samplers));
    let samplers: Vec<_> = (used.changes.iter())
        .map(|change| match &change.entry {
            TableEntry::Sampler(spec) => (change.element, spec.address),
            _ => panic!("not a sampler"),
        })
        .collect();
    let zeros = samplers[0].1;
    assert_eq!(samplers.len(), 3);
    assert_ne!(samplers[1].1, zeros, "the second's clamp");
    assert_eq!(samplers[2], (2, zeros), "the sampler of zeros past them");
    let empty = first_use(&[], 0, false).expect("an empty table");
    assert_eq!(empty.changes.len(), 1, "only the sampler of zeros");
}

/// GTA VI's o4 table: a T# of zeros is the null image, which the device's array starts as, so
/// a first use brings only the others; one of another kind than the program's 2D images (here
/// type 0) is the null image by design.
#[test]
fn a_table_of_t_sharps_brings_only_those_that_are_not_zeros() {
    let mut words = vec![0; 16 * 8];
    words[3 * 8] = 1;
    let used = first_use(&words, 16 * 32, true).expect("used");
    let [change] = used.changes.as_slice() else {
        panic!("{} changes", used.changes.len());
    };
    assert_eq!(change.element, 3);
    assert!(matches!(change.entry, TableEntry::Null));
    let used = first_use(&[0; 16 * 8], 16 * 32, true).expect("zeros");
    assert_eq!((used.key.entries, used.changes.len()), (16, 0));
}

/// An S# with a field no rule takes is refused by name, with its entry.
#[test]
fn an_s_sharp_with_other_fields_is_refused_with_its_entry() {
    let Err(error) = first_use(&[0, 0, 0, 0, 0, 0, 0, 1], 32, false) else {
        panic!("refused");
    };
    assert!(
        error.contains("entry 1 of the S# table at 0x1000"),
        "{error}"
    );
}

/// `FORCE_DEGAMMA` (word 0 bit 20) is such a field: no gfx10 module decodes what a sampler
/// of a table reads (a gfx7 draw's and dispatch's do, `renderer/degamma.rs`), so an S# that
/// asks for it stops by name; a sample is never left encoded without a word.
#[test]
fn an_s_sharp_that_forces_degamma_is_refused_by_name() {
    let forcing = 1 << 20;
    let Err(error) = first_use(&[0, 0, 0, 0, forcing, 0, 0, 0], 32, false) else {
        panic!("refused");
    };
    assert!(error.contains("entry 1 of the S# table"), "{error}");
    assert!(error.contains("00100000"), "{error}");
    use crate::services::renderer::gfx10::dispatch_images::dispatch_samplers;
    let alone = dispatch_samplers(&[(0, [forcing, 0, 0, 0])]);
    let Err(alone) = alone else {
        panic!("refused");
    };
    let text = alone.to_string();
    assert!(text.contains("a sampler with the words"), "{text}");
}
