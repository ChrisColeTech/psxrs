//! What each stage binds: its buffers, textures, samplers and draw words, by its resource
//! plan.

use os::GuestAccess;
use shader::ImageShape;

use super::bindings::{fixed, read};
use super::draw_words::SetUp;
use super::pool::Pool;
use super::read_plan::Cursor;
use super::request::{Bound, KeptTexture, StoredImageSpec, TextureKey, TextureSpec};
use super::samplers;
use super::stages::Stage;
use super::texture_reads::texture_bytes;
use super::texture_reads::texture_patch::texture_bytes_since;
use super::texture_reads::texture_watch;
use super::textures::{self, integer_formats::texel_number};
use crate::model::Error;
use crate::model::descriptors::{BufferView, Sampler, Texture};
use crate::model::texture_format::element;
use crate::services::measured::{self, Kind};
use shader::TexelNumber;

/// What a draw asks the render device, which changes nothing there: whether a render target
/// is at an address, and a texture's kept image with the bytes it was made from.
pub(super) type Device<'a> = (
    &'a dyn Fn(u64) -> bool,
    Lookup<'a>,
    &'a crate::services::platform::HostSpans,
);
pub(super) type Lookup<'a> = &'a dyn Fn(&TextureKey) -> Option<KeptTexture>;

/// A buffer at least this large is bound from guest memory by import, not copied
/// (`Bound::Guest`); below it a copy is cheaper than the import.
const GUEST_BUFFER_MIN: u64 = 64 << 20;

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

/// The texture as a program that addresses it as `shape` reads it: the render target at its
/// address, or its bytes as guest memory holds them now, compared as they are read with those
/// of the image the device keeps for it (`texture_reads`).
fn texture(
    texture: &Texture,
    shape: ImageShape,
    (is_target, kept): (bool, Lookup<'_>),
    reading: (&dyn GuestAccess, &mut Pool),
) -> Result<Bound, Error> {
    if target_read(texture, is_target) {
        if !matches!(shape, ImageShape::Plane | ImageShape::Layers) {
            let at = texture.address;
            let what = format!("the render target at {at:#x} read as {shape:?}, T# {texture:?}");
            return Err(Error::Unsupported(what));
        }
        return Ok(Bound::Target(texture.address, *texture));
    }
    let (memory, pool) = reading;
    // Set up by the draw's first pass (`draw_looks.rs`), with the kept texture it looked
    // since; or both now.
    let ((key, view, count), kept) = match pool.draw_words.take_texture(texture, shape) {
        Some(found) => found,
        None => {
            let set_up = set_up(texture, shape)?;
            (set_up, kept(&set_up.0))
        }
    };
    let since = texture_watch::since(kept.as_ref(), count);
    // Read already this submission, with nothing written since: the same bytes, no read and no
    // compare (`pool.rs`, `docs/waves/M7.md` §21).
    if let Some((bytes, stamp)) = pool.cached_texture(key.address, count) {
        return Ok(Bound::Texture(TextureSpec {
            key,
            view,
            bytes,
            stamp,
        }));
    }
    // The draw's batched answer for exactly this range and stamp, or a look of its own.
    let watched = pool.looks.look(memory, (key.address, count, since));
    let read = |kept, since| {
        let whole = |kept, pool: &mut Pool| {
            let bytes = || texture_bytes(kept, (memory, pool), key.address, count);
            measured::read(Kind::Textures, key.address, count, bytes)
        };
        texture_bytes_since(kept, since, (memory, pool), (key.address, count), whole)
    };
    let (bytes, stamp) = texture_watch::after_look(kept, watched, (key.address, count), read)?;
    pool.cache_texture(key.address, count, bytes.clone(), stamp);
    Ok(Bound::Texture(TextureSpec {
        key,
        view,
        bytes,
        stamp,
    }))
}

#[cfg(test)]
#[path = "tests/bound_watch.rs"]
mod tests;

/// A texture this draw's pixel program stores texels to: its bytes as guest memory holds them,
/// which the device makes a storage image of, and which are written back after the draw
/// (`platform/render/textures.rs::storage`, `docs/waves/M7.md` §20). A store to a render
/// target's address goes to the device's image there, as a dispatch's does
/// (`stored_surfaces.rs`): the target holds what was stored, and nothing is written back.
fn stored_image(
    texture: &Texture,
    shape: ImageShape,
    is_target: &dyn Fn(u64) -> bool,
    (memory, pool): (&dyn GuestAccess, &mut Pool),
) -> Result<Bound, Error> {
    let (key, view, count) = set_up(texture, shape)?;
    let integers = texel_number(texture.number_format) != TexelNumber::Float;
    let (stored, _) = textures::stored_key(texture, shape, (false, integers))?;
    let target = is_target(texture.address);
    // The program writes it, so a kept image is never the one to bind: read the bytes now,
    // once per submission (`pool.rs`).
    let bytes = match target {
        true => Vec::new(),
        false => match pool.cached_texture(key.address, count) {
            Some((bytes, _)) => bytes.bytes().to_vec(),
            None => {
                let bytes = texture_bytes(None, (memory, pool), key.address, count)?;
                pool.cache_texture(key.address, count, bytes.clone(), None);
                bytes.bytes().to_vec()
            }
        },
    };
    Ok(Bound::StorageImage(StoredImageSpec {
        key,
        view,
        stored,
        texture: *texture,
        bytes,
        target,
    }))
}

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
    (is_target, kept, host): Device<'_>,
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
            let sections = memory.sections().ok_or_else(|| {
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
                Bound::Guest(span.base, span.offset, span.bytes),
            ));
            continue;
        }
        // A V# the console can read by the hundred MiB is the live guest memory, imported;
        // copying it per draw is neither affordable nor what the console reads.
        if count > GUEST_BUFFER_MIN
            && let Some(sections) = memory.sections()
            && let Some(span) = host.range(sections, address, count)?
        {
            bound.push((
                buffer.binding,
                Bound::Guest(span.base, span.offset, span.bytes),
            ));
            continue;
        }
        let mut bytes = match pool.read_this_draw(address, count) {
            Some(bytes) => bytes,
            None => {
                let bytes = read(Kind::Buffers, (memory, pool), address, count)?;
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
        // Type 0 names no image: the sample reads zeros (`null_image.rs`).
        let source = match described.kind {
            0 => super::null_image::bound()?,
            _ if image.stored => stored_image(&described, image.shape, is_target, (memory, pool))?,
            _ => {
                let is_target = is_target(described.address);
                texture(&described, image.shape, (is_target, kept), (memory, pool))?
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
        bound.push((binding, Bound::Gds));
    }
    Ok(())
}
