//! What each stage binds: its buffers, textures, samplers and draw words, by its resource
//! plan.

use os::GuestAccess;
use shader::ImageShape;

use super::bindings::{fixed, read};
use super::bound_texture::{stored_image, texture};
use super::draw_words::SetUp;
use super::pool::Pool;
use super::read_plan::Cursor;
use super::request::{Bound, GuestRange, KeptTexture, TextureKey};
use super::samplers;
use super::stages::Stage;
use super::textures::{self, integer_formats::texel_number};
use crate::model::Error;
use crate::model::descriptors::{BufferView, Sampler, Texture};
use crate::model::texture_format::element;
use crate::services::measured::{self, Kind};
use shader::TexelNumber;

/// What a draw asks the render device, which changes nothing there: the render target a
/// texture at an address reads (the one there, or the depth target whose stencil plane it is,
/// `stencil_planes.rs`), and a texture's kept image with the bytes it was made from.
pub(super) type Device<'a> = (
    &'a dyn Fn(u64) -> Option<u64>,
    Lookup<'a>,
    &'a crate::services::platform::HostSpans,
    // The one Global Data Share both draws and dispatches bind (`DispatchState::gds_buffer`);
    // `Some` only when a stage of this draw uses it.
    Option<ash::vk::Buffer>,
);
pub(super) type Lookup<'a> = &'a dyn Fn(&TextureKey) -> Option<KeptTexture>;

fn guest_range(span: &crate::services::platform::HostSpan, at: u64, stored: bool) -> GuestRange {
    GuestRange {
        base: span.base,
        offset: span.offset,
        bytes: span.bytes,
        import: span.import,
        removals: span.removals,
        stored: stored.then_some(at),
        address: at,
    }
}

/// Whether the texture is read as the render target at its address (`is_target`). A
/// block-compressed texture is never a target: its memory was a target's before.
pub(super) fn target_read(texture: &Texture, is_target: bool) -> bool {
    let compressed = element(texture.data_format).is_some_and(|(_, block)| block > 1);
    is_target && !compressed
}

/// The texture's key and view as a program that addresses it as `shape` reads it, and its
/// bytes' length.
pub(super) fn set_up(texture: &Texture, shape: ImageShape) -> Result<SetUp, Error> {
    let set_up = || {
        // A program compiled for an image of integer texels binds the integer view.
        let integers = texel_number(texture.number_format) != TexelNumber::Float;
        let (key, view) = textures::shaped(texture, shape, (false, integers))?;
        key.surface.layout().map(|layout| (key, view, layout.bytes))
    };
    measured::spent(measured::Span::TextureSetup, set_up)
}

#[cfg(test)]
#[path = "tests/bound_watch.rs"]
mod tests;

/// The stage's descriptor set by binding, as its resource plan lays it out. After an error,
/// the buffers read for it so far go back to the pool.
pub(super) fn bound(
    stage: &Stage,
    memory: &dyn GuestAccess,
    device: Device<'_>,
    pool: &mut Pool,
) -> Result<Vec<(u32, Bound)>, Error> {
    pool.described(
        &stage.module.reads,
        &stage.user_data,
        memory,
        |words, pool| {
            let fill = |pool: &mut Pool, bound: &mut Vec<_>| {
                add(stage, (memory, pool), device, bound, words)
            };
            pool.all(fill, Pool::keep_bound)
        },
    )
}

fn add(
    stage: &Stage,
    (memory, pool): (&dyn GuestAccess, &mut Pool),
    (is_target, kept, host, gds): Device<'_>,
    bound: &mut Vec<(u32, Bound)>,
    words: &mut Cursor<'_>,
) -> Result<(), Error> {
    let plan = &stage.module.resources;
    for buffer in &plan.buffers {
        let view = BufferView::from_words(fixed(words.next()?));
        let (address, count) = (view.address, view.bytes());
        // A buffer the program stores to must be guest memory itself: a copy would keep the
        // writes, so the range is imported (`Bound::Guest`) whatever its size.
        if buffer.stored {
            // Only writes put off to this range land first, not every one (`sections_for`).
            let sections = memory.sections_for(address, count).ok_or_else(|| {
                Error::Request(format!(
                    "a draw that stores to the buffer at {address:#x}, with no guest sections"
                ))
            })?;
            let span = host.range(sections, address, count)?.ok_or_else(|| {
                Error::Unsupported(format!(
                    "a draw that stores to the buffer at {address:#x} ({count:#x} bytes), which \
                     no live guest section holds"
                ))
            })?;
            bound.push((
                buffer.binding,
                Bound::Guest(guest_range(&span, address, true)),
            ));
            continue;
        }
        // The console's shader reads the live memory when it runs, so a large buffer is bound
        // from it (imported): a V# may cover hundreds of KiB of which a draw reads a few
        // dwords. A writer of guest memory that runs before the draw does on the device first
        // finishes it (`DeviceRenderer::live_reads`). A small one is copied on a card with
        // memory of its own (`HostSpans::copies`). The copy is taken here, as the command
        // thread builds this draw: after the guest's submit that holds it and after every
        // earlier draw's, and before the device runs the draw, where an in-place read happens.
        if count >= 4
            && !host.copies(count)
            && let Some(sections) = memory.sections_for(address, count.next_multiple_of(4))
            && let Some(span) = host.range(sections, address, count.next_multiple_of(4))?
            && host.binds(&span)
        {
            super::list_trace::live(buffer.binding, (address, count), memory);
            bound.push((
                buffer.binding,
                Bound::Guest(guest_range(&span, address, false)),
            ));
            continue;
        }
        let mut bytes = match pool.read_this_draw(address, count) {
            Some(bytes) => bytes,
            None => {
                let read = read(Kind::Buffers, (memory, pool), address, count);
                let bytes = read.map_err(|error| match error {
                    Error::Guest(why) => {
                        let binding = buffer.binding;
                        Error::Guest(format!("{why}; binding {binding}, V# {view:?}"))
                    }
                    other => other,
                })?;
                pool.read_in_this_draw(address, &bytes);
                bytes
            }
        };
        // The program reads whole dwords, and a buffer needs at least one.
        bytes.resize(bytes.len().next_multiple_of(4).max(4), 0);
        bound.push((buffer.binding, Bound::Storage(bytes)));
    }
    for image in &plan.images {
        let described = Texture::from_words(fixed(words.next()?));
        super::list_trace::texture(image.binding, &described, memory);
        // Type 0 names no image: the sample reads zeros (`null_image.rs`).
        let source = match described.kind {
            0 => super::null_image::bound()?,
            _ if image.stored => stored_image(&described, image.shape, is_target, (memory, pool))?,
            _ => {
                let target = is_target(described.address);
                texture(&described, image.shape, (target, kept), (memory, pool))?
            }
        };
        bound.push((image.binding, source));
    }
    for sampler in &plan.samplers {
        let described = Sampler::from_words(fixed(words.next()?));
        let spec = samplers::sampler(&described)?;
        bound.push((sampler.binding, Bound::Sampler(spec)));
    }
    if let Some(binding) = plan.words_binding {
        let mut block = vec![0u8; plan.words.len() * 4];
        for planned in &plan.words {
            let word = words.next()?;
            let at = planned.index as usize * 4;
            let slot = block.get_mut(at..at + 4);
            let (Some(slot), Some(word)) = (slot, word.first()) else {
                return Err(Error::Request("a draw word outside its block".to_owned()));
            };
            slot.copy_from_slice(&word.to_le_bytes());
        }
        bound.push((binding, Bound::Words(block)));
    }
    if let Some(binding) = stage.module.gds {
        let buffer = gds.ok_or_else(|| {
            Error::Driver("a draw that appends to the Global Data Share has no buffer".to_owned())
        })?;
        bound.push((binding, Bound::Gds(buffer)));
    }
    Ok(())
}
