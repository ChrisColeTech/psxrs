//! A use's changes written to its kept table (`tables.rs`): every new T#'s texture made first,
//! together (`texture_batch.rs`), then each changed element set and the changed ones written.

use std::collections::hash_map::Entry;
use std::sync::Arc;

use shader::ImageShape;

use super::super::sampler_cache::Samplers;
use super::super::sets::shown_view;
use super::super::textures::Textures;
use super::table_set::{DeviceTable, Elements, TableImage};
use super::{DeviceTables, TableImageIndex};
use crate::model::Error;
use crate::services::phases::{Phase, timed};
use crate::services::platform::Context;
use crate::services::platform::resources::Image;
use crate::services::renderer::request::{TableChange, TableEntry, TableKey, TableKind, TableUse};

/// A use that changes this many elements or more is logged with its cost.
const LOGGED_CHANGES: usize = 64;

impl DeviceTables {
    /// The table `used` names, made when new, with its changes written. A second use of a
    /// table in one draw brings the same changes, already written.
    pub(super) fn apply(
        &mut self,
        context: &Arc<Context>,
        used: &TableUse,
        repeated: bool,
        (textures, samplers): (&mut Textures, &mut Samplers),
    ) -> Result<Arc<DeviceTable>, Error> {
        let key = used.key;
        let index = self.index.clone();
        let table = match self.tables.entry(key) {
            Entry::Occupied(found) => found.into_mut(),
            Entry::Vacant(place) => {
                let kind = super::super::key_parts::table_kind(key.kind);
                let made = DeviceTable::create(context, key.elements(), kind)?;
                place.insert(Arc::new(made))
            }
        };
        let changes = !used.changes.is_empty();
        // In step: the device has had the use's changes before these, or (a second use in the
        // draw) these too.
        let wanted = used.step + u64::from(repeated && changes);
        if table.step != wanted {
            return Err(out_of_step(key, table.step, used.step));
        }
        if repeated || !changes {
            return Ok(Arc::clone(table));
        }
        let Some(held) = Arc::get_mut(table) else {
            let what = format!("the kept table at {:#x} is held by a draw", key.address);
            return Err(Error::Driver(what));
        };
        let new: Vec<_> = (used.changes.iter())
            .filter_map(|change| match &change.entry {
                TableEntry::New(texture) => Some(texture),
                _ => None,
            })
            .collect();
        let started = std::time::Instant::now();
        let mut made = timed(Phase::Textures, || textures.images(&new))?.into_iter();
        let mut written = Vec::with_capacity(used.changes.len());
        for change in &used.changes {
            let images: &mut dyn Iterator<Item = Arc<Image>> = &mut made;
            let parts = (images, &index, &mut *samplers);
            set(&mut held.elements, change, key, parts)?;
            written.push(change.element);
        }
        written.sort_unstable();
        written.dedup();
        timed(Phase::Textures, || held.write(&written));
        held.step += 1;
        // The cost of a table's first use, and of any large change, for the run's log.
        if used.changes.len() >= LOGGED_CHANGES {
            let bytes: usize = new.iter().map(|it| it.bytes.len()).sum();
            eprintln!(
                "kept table at {:#x}: step {}, {} changed, {} new textures ({:.1} MiB), written \
                 in {:.1} ms",
                key.address,
                used.step,
                used.changes.len(),
                new.len(),
                bytes as f64 / f64::from(1 << 20),
                started.elapsed().as_secs_f64() * 1e3
            );
        }
        Ok(Arc::clone(table))
    }
}

/// One changed element, as its entry says. `made` holds the new textures' images in order.
fn set(
    elements: &mut Elements,
    change: &TableChange,
    key: TableKey,
    (made, index, samplers): (
        &mut dyn Iterator<Item = Arc<Image>>,
        &TableImageIndex,
        &mut Samplers,
    ),
) -> Result<(), Error> {
    let at = change.element as usize;
    let wrong = || Error::Driver(format!("element {at} of the kept table {key:?}"));
    let shape: Option<ImageShape> = match key.kind {
        TableKind::Images(shape) => Some(shape),
        TableKind::Samplers => None,
    };
    match (elements, &change.entry, shape) {
        (Elements::Images(images), entry, Some(shape)) => {
            let image = match entry {
                TableEntry::Null => None,
                TableEntry::Made(made) => Some(Arc::clone(made)),
                TableEntry::As(first) => images.get(*first as usize).cloned().flatten(),
                TableEntry::New(texture) => {
                    let image = made.next().ok_or_else(wrong)?;
                    let shown = shown_view(&texture.view, texture.key.format);
                    let view = image.sampled_view(shown)?;
                    let made = Arc::new(TableImage {
                        _image: image,
                        view,
                    });
                    index.insert(change.words, shape, &made);
                    Some(made)
                }
                TableEntry::Sampler(_) => return Err(wrong()),
            };
            *images.get_mut(at).ok_or_else(wrong)? = image;
        }
        (Elements::Samplers(all), TableEntry::Sampler(spec), None) => {
            *all.get_mut(at).ok_or_else(wrong)? = Some(samplers.get(spec)?);
        }
        _ => return Err(wrong()),
    }
    Ok(())
}

fn out_of_step(key: TableKey, device: u64, draw: u64) -> Error {
    Error::Driver(format!(
        "the kept table at {:#x} is out of step: the device has had {device} changes, the draw \
         brings changes after {draw}",
        key.address
    ))
}
