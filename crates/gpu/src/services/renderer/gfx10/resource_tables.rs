//! A program's bindless tables of T#s and S#s (`shader::TableImageResource`,
//! `TableSamplerResource`) as kept tables (`renderer/kept_tables.rs`): each draw brings only
//! the entries that changed since the device last had the table.

use std::collections::HashMap;

use shader::{BufferShape, FetchedBuffer, ImageShape};

use super::{Sources, read, sampler_spec};
use crate::constants::gfx10_draw::{SAMPLER_ENTRY_BYTES, TABLE_ENTRIES_COUNTED, TABLE_ENTRY_BYTES};
use crate::model::Error;
use crate::model::gfx10::descriptors::Image;
use crate::services::renderer::request::{Bound, TableEntry, TableKey, TableKind};
use os::GuestAccess;

/// A table's key: its address and whole entries of its kind, from its V#: its size is its
/// records, times its stride when it has one. The device refuses one past its limits by name.
fn key(words: [u32; 4], kind: TableKind) -> Result<TableKey, Error> {
    let (what, entry) = match kind {
        TableKind::Images(_) => ("T#s", TABLE_ENTRY_BYTES),
        TableKind::Samplers => ("S#s", SAMPLER_ENTRY_BYTES),
    };
    let shape = BufferShape::of(words);
    let shape = shape.map_err(|error| Error::Shader(format!("a table: {error}")))?;
    let table = FetchedBuffer {
        shape,
        descriptor: words,
        offset: 0,
        scalar_offset: 0,
        index: None,
    };
    let (address, stride) = (table.address(), u64::from(table.stride()));
    let records = u64::from(table.records());
    let size = if stride == 0 {
        records
    } else {
        stride * records
    };
    let entries = u32::try_from(size / entry).ok().filter(|it| *it < u32::MAX);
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

/// A kept table of T#s: the entries that changed since the device last had it. A T# of zeros
/// is the null image, as the console reads one as 0; one the device has an image for is that
/// image; one seen earlier in this use is that element's; a render target drawn earlier is
/// that target, as a T# that is it shows it (`resource_textures.rs`); any other is read as a
/// texture is, as its own kind of image with integer texels as integers (`table_entry`: the
/// table holds every kind, the program reads only its own). A stored image, or a T# no rule
/// takes, is refused by name with its entry.
pub(super) fn table_bound(
    sources: Sources<'_>,
    words: [u32; 4],
    shape: ImageShape,
) -> Result<Bound, Error> {
    let key = key(words, TableKind::Images(shape))?;
    let guest = sources.guest;
    first_sight(key, guest.memory);
    let rendered = guest.rendered;
    let shows_target = |words: &[u32; 8]| {
        Image::from_words(*words).is_ok_and(|image| {
            let at = image.texture.address;
            rendered.at(at).is_some() || rendered.stored.at(at).is_some()
        })
    };
    let targets = (
        rendered.changes,
        &shows_target as &dyn Fn(&[u32; 8]) -> bool,
    );
    let mut seen: HashMap<[u32; 8], u32> = HashMap::new();
    let used = guest
        .tables
        .use_of(key, (guest.memory, targets), |element, words| {
            if words == [0; 8] {
                return Ok(TableEntry::Null);
            }
            if let Some(first) = seen.get(&words) {
                return Ok(TableEntry::As(*first));
            }
            seen.insert(words, element);
            // Of another kind: no binding of this type reads it (lead, 2026-12-06).
            if super::texture::other_kind(words, shape) {
                return Ok(TableEntry::Null);
            }
            let made = (!shows_target(&words)).then(|| guest.table_images.made(&words, shape));
            if let Some(made) = made.flatten() {
                return Ok(TableEntry::Made(made));
            }
            let at = (guest.memory, guest.textures);
            let unbuilt = |reason: String| owed((key.address, element), words, &reason);
            match super::texture::table_entry(words, shape, guest.rendered, at) {
                Ok(Bound::Texture(texture)) => Ok(TableEntry::New(texture)),
                Ok(Bound::Target(address, texture)) => Ok(TableEntry::Target(address, texture)),
                Ok(_) => Ok(unbuilt("a stored image".into())),
                Err(Error::Unsupported(reason)) => Ok(unbuilt(reason)),
                Err(error) => Err(error),
            }
        })?;
    Ok(Bound::Table(used))
}

thread_local! {
    /// The program whose resources are being bound, for `owed`'s line (`stage.rs` names it).
    static PROGRAM: std::cell::RefCell<String> = const { std::cell::RefCell::new(String::new()) };
}

/// Names the program whose tables are bound next.
pub(in crate::services::renderer::gfx10) fn binding(program: String) {
    PROGRAM.with_borrow_mut(|it| *it = program);
}

/// An entry of the program's kind that no rule builds yet: the null image until it is built
/// (lead, 2026-12-06: owed work, counted at first sight). Named once, by its words.
fn owed((table, element): (u64, u32), words: [u32; 8], reason: &str) -> TableEntry {
    static NAMED: std::sync::Mutex<Vec<[u32; 8]>> = std::sync::Mutex::new(Vec::new());
    let first = NAMED.lock().is_ok_and(|mut named| {
        let new = !named.contains(&words);
        new.then(|| named.push(words));
        new
    });
    if first {
        let program = PROGRAM.with_borrow(Clone::clone);
        eprintln!(
            "kept table at {table:#x}: entry {element} ({words:08x?}) is null until built, \
             program {program}: {reason}"
        );
    }
    TableEntry::Null
}

/// A kept table of S#s: each changed S# made as any S# is; a new table brings every element,
/// the sampler of zeros past them, which an index past the table's whole S#s picks, included.
/// An S# with a field no rule takes is refused by name.
pub(super) fn sampler_table(sources: Sources<'_>, words: [u32; 4]) -> Result<Bound, Error> {
    let key = key(words, TableKind::Samplers)?;
    let guest = sources.guest;
    first_sight(key, guest.memory);
    // An S# is never a target.
    let never = |_: &[u32; 8]| false;
    let targets = (guest.rendered.changes, &never as &dyn Fn(&[u32; 8]) -> bool);
    let used = guest
        .tables
        .use_of(key, (guest.memory, targets), |element, words| {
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
    let TableKind::Images(shape) = key.kind else {
        eprintln!("bindless table at {address:#x}: {entries} S#s");
        return;
    };
    let refused = |words| super::texture::entry_refused(words, shape);
    let other = |words| super::texture::other_kind(words, shape);
    let counted = match u64::from(entries) <= TABLE_ENTRIES_COUNTED {
        true => read(memory, address, key.bytes())
            .map(|it| super::super::table_use::counted(&it, (refused, other))),
        false => Err(Error::Unsupported("too many to count".into())),
    };
    let counted = counted.unwrap_or_else(|error| format!("its T#s unread: {error}"));
    eprintln!("bindless table at {address:#x}: {entries} T#s as {shape:?} ({counted})");
}

#[cfg(test)]
#[path = "tests/sampler_tables.rs"]
mod tests;
