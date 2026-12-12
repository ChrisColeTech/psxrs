//! A draw's sampled and stored-to textures (`bound.rs` gives the rest of a stage's bindings).

use os::GuestAccess;
use shader::{ImageShape, TexelNumber};

use super::bound::{Lookup, target_read};
use super::pool::Pool;
use super::request::{Bound, StoredImageSpec, TextureSpec};
use super::texture_reads::texture_bytes;
use super::texture_reads::texture_patch::texture_bytes_since;
use super::texture_reads::texture_watch;
use super::textures::{self, integer_formats::texel_number};
use crate::model::Error;
use crate::model::descriptors::Texture;
use crate::services::measured::{self, Kind};

/// The texture as a program that addresses it as `shape` reads it: the render target it reads
/// (`target`: the one at its address, or the depth target whose stencil plane is there), or
/// its bytes as guest memory holds them now, compared as they are read with those of the
/// image the device keeps for it (`texture_reads`).
pub(super) fn texture(
    texture: &Texture,
    shape: ImageShape,
    (target, kept): (Option<u64>, Lookup<'_>),
    reading: (&dyn GuestAccess, &mut Pool),
) -> Result<Bound, Error> {
    if let Some(target) = target.filter(|_| target_read(texture, true)) {
        if !matches!(shape, ImageShape::Plane | ImageShape::Layers) {
            let what =
                format!("the render target at {target:#x} read as {shape:?}, T# {texture:?}");
            return Err(Error::Unsupported(what));
        }
        return Ok(Bound::Target(target, *texture));
    }
    let (memory, pool) = reading;
    // Set up by the draw's first pass (`draw_looks.rs`), with the kept texture it looked
    // since; or both now.
    let ((key, view, count), kept) = match pool.draw_words.take_texture(texture, shape) {
        Some(found) => found,
        None => {
            let set_up = pool.draw_words.set_up(texture, shape)?;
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
    let looked = texture_watch::after_look(kept, watched, (key.address, count), read);
    let (bytes, stamp) = looked.map_err(|error| match error {
        Error::Guest(why) => Error::Guest(format!("{why}; as {shape:?}, T# {texture:?}")),
        other => other,
    })?;
    pool.cache_texture(key.address, count, bytes.clone(), stamp);
    Ok(Bound::Texture(TextureSpec {
        key,
        view,
        bytes,
        stamp,
    }))
}

/// A texture this draw's pixel program stores texels to: its bytes as guest memory holds them,
/// which the device makes a storage image of, and which are written back after the draw
/// (`platform/render/textures.rs::storage`, `docs/waves/M7.md` §20). A store to a render
/// target's address goes to the device's image there, as a dispatch's does
/// (`stored_surfaces.rs`): the target holds what was stored, and nothing is written back.
pub(super) fn stored_image(
    texture: &Texture,
    shape: ImageShape,
    is_target: &dyn Fn(u64) -> Option<u64>,
    (memory, pool): (&dyn GuestAccess, &mut Pool),
) -> Result<Bound, Error> {
    let (key, view, count) = pool.draw_words.set_up(texture, shape)?;
    let integers = texel_number(texture.number_format) != TexelNumber::Float;
    let (stored, _) = textures::stored_key(texture, shape, (false, integers))?;
    let at = texture.address;
    let target = match is_target(at) {
        Some(target) if target != at => {
            let what = format!("a draw that stores to the stencil plane at {at:#x}");
            return Err(Error::Unsupported(what));
        }
        found => found.is_some(),
    };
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
