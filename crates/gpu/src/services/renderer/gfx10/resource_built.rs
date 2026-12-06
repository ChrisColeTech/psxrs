//! The V#s, S#s and T#s a program builds in its registers (`shader::BuiltResource`,
//! `shader::BuiltImageResource`, a T# or an S# loaded from a bindless table among them): worked
//! out for the draw from its user data and the memory its tables are in, then bound as a
//! buffer, a sampler or a texture is.

use shader::{BufferShape, CompiledShader, FetchedBuffer, ImageShape, ResourcePlan};

use super::{Sources, read, sampler_bound, sampler_spec};
use crate::constants::gfx10_draw::{
    SAMPLER_ENTRY_BYTES, TABLE_ENTRIES_COUNTED, TABLE_ENTRIES_LIMIT, TABLE_ENTRY_BYTES,
};
use crate::model::Error;
use crate::services::renderer::request::Bound;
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

/// A bindless table's address and its whole entries of `entry` bytes, from its V#: its size is
/// its records, times its stride when it has one. A table past the limit is refused by name.
fn entries(words: [u32; 4], entry: u64, what: &str) -> Result<(u64, u64), Error> {
    let (address, entries) = extent(words, entry, what)?;
    if entries > TABLE_ENTRIES_LIMIT {
        return Err(Error::Unsupported(format!(
            "a bindless table of {entries} {what} at {address:#x}, past {TABLE_ENTRIES_LIMIT}"
        )));
    }
    Ok((address, entries))
}

/// A table of T#s past the limit, refused with how many of its T#s aren't zeros and how many
/// of those differ: what binding only the ones in use would have to make.
fn past_limit(memory: &dyn GuestAccess, address: u64, entries: u64) -> Error {
    let readable = entries <= TABLE_ENTRIES_COUNTED;
    let bytes = readable.then(|| read(memory, address, entries * TABLE_ENTRY_BYTES));
    let bytes = bytes.unwrap_or_else(|| Err(Error::Unsupported("too many to count".into())));
    let counted = bytes.map(|bytes| super::super::table_use::counted(&bytes));
    let counted = counted.unwrap_or_else(|error| format!("its T#s unread: {error}"));
    Error::Unsupported(format!(
        "a bindless table of {entries} T#s at {address:#x} ({counted}), past {TABLE_ENTRIES_LIMIT}"
    ))
}

/// A table's address and whole entries, as `entries`, with no limit.
fn extent(words: [u32; 4], entry: u64, what: &str) -> Result<(u64, u64), Error> {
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
    let entries = size / entry;
    first_sight(address, entries, what);
    Ok((address, entries))
}

/// Every whole T# in a bindless table's memory, then the null image (`TableImageResource`).
/// A T# of zeros is the null image too, as the console reads one as 0. A table past the
/// limit, or a T# that is a render target or a stored image, is refused by name.
fn table_bound(sources: Sources<'_>, words: [u32; 4], shape: ImageShape) -> Result<Bound, Error> {
    let (address, entries) = extent(words, TABLE_ENTRY_BYTES, "T#s")?;
    if entries > TABLE_ENTRIES_LIMIT {
        return Err(past_limit(sources.guest.memory, address, entries));
    }
    let bytes = read(sources.guest.memory, address, entries * TABLE_ENTRY_BYTES)?;
    let mut bound = Vec::with_capacity(entries as usize + 1);
    for (entry, chunk) in bytes.as_chunks::<32>().0.iter().enumerate() {
        let words: [u32; 8] = std::array::from_fn(|index| {
            let at = index * 4;
            u32::from_le_bytes([chunk[at], chunk[at + 1], chunk[at + 2], chunk[at + 3]])
        });
        if words == [0; 8] {
            bound.push(None);
            continue;
        }
        match sources.texture(words, shape)? {
            Bound::Texture(texture) => bound.push(Some(texture)),
            _ => {
                return Err(Error::Unsupported(format!(
                    "entry {entry} of the bindless table at {address:#x} is a render target or \
                     a stored image"
                )));
            }
        }
    }
    bound.push(None);
    Ok(Bound::Textures(bound))
}

/// Every whole S# in a bindless table's memory, made as any S# is, then a sampler of zeros,
/// which an index past the table's whole S#s picks (`TableSamplerResource`). An S# with a
/// field no rule takes is refused by name, with its entry.
fn sampler_table(sources: Sources<'_>, words: [u32; 4]) -> Result<Bound, Error> {
    let (address, entries) = entries(words, SAMPLER_ENTRY_BYTES, "S#s")?;
    let bytes = read(sources.guest.memory, address, entries * SAMPLER_ENTRY_BYTES)?;
    let mut bound = Vec::with_capacity(entries as usize + 1);
    for (entry, chunk) in bytes.as_chunks::<16>().0.iter().enumerate() {
        let words: [u32; 4] = std::array::from_fn(|index| {
            let at = index * 4;
            u32::from_le_bytes([chunk[at], chunk[at + 1], chunk[at + 2], chunk[at + 3]])
        });
        let named = |error: Error| {
            Error::Unsupported(format!(
                "entry {entry} of the S# table at {address:#x}: {error}"
            ))
        };
        bound.push(sampler_spec(words).map_err(named)?);
    }
    bound.push(sampler_spec([0; 4])?);
    Ok(Bound::Samplers(bound))
}

/// Prints each table's place and size the first time a draw binds it (W-BUFFERS measures
/// GTA VI's tables with it).
fn first_sight(address: u64, entries: u64, what: &str) {
    static SEEN: std::sync::Mutex<Vec<(u64, u64)>> = std::sync::Mutex::new(Vec::new());
    let Ok(mut seen) = SEEN.lock() else {
        return;
    };
    if !seen.contains(&(address, entries)) {
        seen.push((address, entries));
        eprintln!("bindless table at {address:#x}: {entries} {what}");
    }
}

#[cfg(test)]
#[path = "tests/sampler_tables.rs"]
mod tests;
