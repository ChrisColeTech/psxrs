//! The V#s, S#s and T#s a program builds in its registers (`shader::BuiltResource`,
//! `shader::BuiltImageResource`, a T# or an S# loaded from a bindless table among them): worked
//! out for the draw from its user data and the memory its tables are in, then bound as a
//! buffer, a sampler or a texture is.

use std::collections::HashMap;

use shader::{BufferShape, CompiledShader, FetchedBuffer, ImageShape, ResourcePlan};

use super::{Sources, read, sampler_bound, sampler_spec};
use crate::constants::gfx10_draw::{SAMPLER_ENTRY_BYTES, TABLE_ENTRIES_COUNTED, TABLE_ENTRY_BYTES};
use crate::model::Error;
use crate::services::renderer::request::{Bound, TableEntry, TableKey, TableKind};
use os::GuestAccess;

/// Each built descriptor's binding.
pub(super) fn bound(
    program: &CompiledShader,
    plan: &ResourcePlan,
    sources: Sources<'_>,
) -> Result<Vec<(u32, Bound)>, Error> {
    let tables = plan.table_images.len() + plan.table_samplers.len();
    if plan.built.is_empty() && plan.built_images.is_empty() && tables == 0 {
        return Ok(Vec::new());
    }
    let mut reason = None;
    let mut word = |address: u64| {
        let mut bytes = [0; 4];
        let read = sources.guest.memory.read(address, &mut bytes);
        read.map_err(|error| reason.get_or_insert(error)).ok()?;
        Some(u32::from_le_bytes(bytes))
    };
    let words = program.built_descriptors(sources.user_data, &mut word);
    let images = program.built_images(sources.user_data, &mut word);
    let tables = program.table_descriptors(sources.user_data, &mut word);
    let sampler_tables = program.sampler_table_descriptors(sources.user_data, &mut word);
    if let Some(reason) = reason {
        return Err(Error::Guest(format!("a built descriptor: {reason}")));
    }
    let failed = |error: shader::Error| Error::Shader(format!("a built descriptor: {error}"));
    let (words, images) = (words.map_err(failed)?, images.map_err(failed)?);
    let (tables, sampler_tables) = (tables.map_err(failed)?, sampler_tables.map_err(failed)?);
    let pairs = plan.built.iter().zip(words);
    let mut found = pairs
        .map(|(planned, words)| {
            let made = match planned.sampler {
                true => sampler_bound(words)?,
                false => sources.buffer(words)?,
            };
            Ok((planned.binding, made))
        })
        .collect::<Result<Vec<_>, Error>>()?;
    for (planned, words) in plan.built_images.iter().zip(images) {
        found.push((planned.binding, sources.texture(words, planned.shape)?));
    }
    for (planned, table) in plan.table_images.iter().zip(tables) {
        found.push((planned.binding, table_bound(sources, table, planned.shape)?));
    }
    for (planned, table) in plan.table_samplers.iter().zip(sampler_tables) {
        found.push((planned.binding, sampler_table(sources, table)?));
    }
    Ok(found)
}

/// A table's key: its address and whole entries of its kind, from its V#: its size is its
/// records, times its stride when it has one. The device refuses one past its limits by name.
fn key(words: [u32; 4], kind: TableKind) -> Result<TableKey, Error> {
    let (what, entry) = match kind {
        TableKind::Images(_) => ("T#s", TABLE_ENTRY_BYTES),
        TableKind::Samplers => ("S#s", SAMPLER_ENTRY_BYTES),
    };
    let (address, entries) = extent(words, entry)?;
    let entries = u32::try_from(entries).ok().filter(|it| *it < u32::MAX);
    let entries = entries.ok_or_else(|| {
        Error::Unsupported(format!(
            "a bindless table of {what} at {address:#x} past 2^32"
        ))
    })?;
    Ok(TableKey {
        address,
        entries,
        kind,
    })
}

/// A table's address and whole entries of `entry` bytes.
fn extent(words: [u32; 4], entry: u64) -> Result<(u64, u64), Error> {
    let shape = BufferShape::of(words);
    let shape = shape.map_err(|error| Error::Shader(format!("a table: {error}")))?;
    let table = FetchedBuffer {
        shape,
        descriptor: words,
        offset: 0,
        scalar_offset: 0,
        index: None,
    };
    let (address, stride, records) = (
        table.address(),
        u64::from(table.stride()),
        u64::from(table.records()),
    );
    let size = if stride == 0 {
        records
    } else {
        stride * records
    };
    Ok((address, size / entry))
}

/// A kept table of T#s (`TableImageResource`, `renderer/kept_tables.rs`): the entries that
/// changed since the device last had it. A T# of zeros is the null image, as the console reads
/// one as 0; one the device has an image for is that image; one seen earlier in this use is
/// that element's; any other is read as a texture is. A T# that is a render target or a stored
/// image, or one no rule takes, is refused by name with its entry.
fn table_bound(sources: Sources<'_>, words: [u32; 4], shape: ImageShape) -> Result<Bound, Error> {
    let key = key(words, TableKind::Images(shape))?;
    let guest = sources.guest;
    first_sight(key, guest.memory);
    let mut seen: HashMap<[u32; 8], u32> = HashMap::new();
    let used = guest.tables.use_of(key, guest.memory, |element, words| {
        if words == [0; 8] {
            return Ok(TableEntry::Null);
        }
        if let Some(first) = seen.get(&words) {
            return Ok(TableEntry::As(*first));
        }
        seen.insert(words, element);
        if let Some(made) = guest.table_images.made(&words, shape) {
            return Ok(TableEntry::Made(made));
        }
        let named = |what: String| {
            Error::Unsupported(format!(
                "entry {element} of the bindless table at {:#x}: {what}",
                key.address
            ))
        };
        match sources.texture(words, shape) {
            Ok(Bound::Texture(texture)) => Ok(TableEntry::New(texture)),
            Ok(_) => Err(named("a render target or a stored image".into())),
            Err(error) => Err(named(error.to_string())),
        }
    })?;
    Ok(Bound::Table(used))
}

/// A kept table of S#s (`TableSamplerResource`): each changed S# made as any S# is; the
/// device's array starts as samplers of zeros, the last one, which an index past the table's
/// whole S#s picks, included. An S# with a field no rule takes is refused by name.
fn sampler_table(sources: Sources<'_>, words: [u32; 4]) -> Result<Bound, Error> {
    let key = key(words, TableKind::Samplers)?;
    let guest = sources.guest;
    first_sight(key, guest.memory);
    let used = guest.tables.use_of(key, guest.memory, |element, words| {
        let [a, b, c, d, ..] = words;
        let named = |error: Error| {
            Error::Unsupported(format!(
                "entry {element} of the S# table at {:#x}: {error}",
                key.address
            ))
        };
        Ok(TableEntry::Sampler(
            sampler_spec([a, b, c, d]).map_err(named)?,
        ))
    })?;
    Ok(Bound::Table(used))
}

/// Prints each table's place and size the first time a draw binds it, and for T#s how many
/// aren't zeros, differ, the surfaces they show and their memory (`table_use.rs`): what the
/// device's first use of it makes.
fn first_sight(key: TableKey, memory: &dyn GuestAccess) {
    static SEEN: std::sync::Mutex<Vec<TableKey>> = std::sync::Mutex::new(Vec::new());
    let Ok(mut seen) = SEEN.lock() else {
        return;
    };
    if seen.contains(&key) {
        return;
    }
    seen.push(key);
    let (address, entries) = (key.address, key.entries);
    let TableKind::Images(_) = key.kind else {
        eprintln!("bindless table at {address:#x}: {entries} S#s");
        return;
    };
    let counted = match u64::from(entries) <= TABLE_ENTRIES_COUNTED {
        true => read(memory, address, key.bytes()).map(|it| super::super::table_use::counted(&it)),
        false => Err(Error::Unsupported("too many to count".into())),
    };
    let counted = counted.unwrap_or_else(|error| format!("its T#s unread: {error}"));
    eprintln!("bindless table at {address:#x}: {entries} T#s ({counted})");
}

#[cfg(test)]
#[path = "tests/sampler_tables.rs"]
mod tests;
