//! What each stage binds: its buffers, textures, samplers and draw words, by its resource
//! plan.

use os::GuestAccess;
use shader::{ImageShape, WordPath};

use super::bindings::{fixed, read};
use super::pool::Pool;
use super::request::{Bound, KeptTexture, TextureBytes, TextureKey, TextureSpec};
use super::stages::{Stage, words_at};
use super::texture_reads::texture_bytes;
use super::{samplers, textures};
use crate::model::Error;
use crate::model::descriptors::{BufferView, Sampler, Texture};
use crate::model::texture_format::element;
use crate::services::measured::{self, Kind};
use crate::services::watch_check;

/// What a draw asks the render device, which changes nothing there: whether a render target
/// is at an address, and a texture's kept image with the bytes it was made from.
pub(super) type Device<'a> = (&'a dyn Fn(u64) -> bool, Lookup<'a>);
pub(super) type Lookup<'a> = &'a dyn Fn(&TextureKey) -> Option<KeptTexture>;

/// The texture as a program that addresses it as `shape` reads it: the render target at its
/// address, or its bytes as guest memory holds them now, compared as they are read with those
/// of the image the device keeps for it (`texture_reads`).
fn texture(
    texture: &Texture,
    shape: ImageShape,
    (is_target, kept): (bool, Lookup<'_>),
    reading: (&dyn GuestAccess, &mut Pool),
) -> Result<Bound, Error> {
    // A block-compressed texture is never a target: its memory was a target's before.
    let compressed = element(texture.data_format).is_some_and(|(_, block)| block > 1);
    if is_target && !compressed {
        if shape != ImageShape::Plane {
            let at = texture.address;
            return Err(Error::Unsupported(format!(
                "the render target at {at:#x} read as {shape:?}"
            )));
        }
        return Ok(Bound::Target(texture.address, *texture));
    }
    let (key, view) = textures::texture(texture, shape)?;
    let count = key.surface.layout()?.bytes;
    let kept = kept(&key).filter(|kept| kept.bytes().len() as u64 == count);
    // READS.md (g): look before any read. Unchanged since the look before the kept bytes were
    // read means memory holds those bytes now: this look listed no page of the range, so its
    // stamp is as good as theirs. Any other answer, or checking, reads and compares in full.
    let since = kept.as_ref().and_then(KeptTexture::stamp);
    let watched = reading.0.watch(key.address, count, since);
    let compared = kept.is_some();
    let kept = match kept {
        Some(kept) if skip(&watched, compared) => {
            watch_check::note_skipped();
            let (bytes, stamp) = (TextureBytes::Kept(kept), watched.stamp);
            return Ok(Bound::Texture(TextureSpec {
                key,
                view,
                bytes,
                stamp,
            }));
        }
        kept => kept,
    };
    let bytes = measured::read(Kind::Textures, key.address, count, || {
        texture_bytes(kept, reading, key.address, count)
    })?;
    let same = matches!(bytes, TextureBytes::Kept(_));
    watch_check::note(&watched, compared, same, (key.address, count));
    let stamp = watched.stamp;
    Ok(Bound::Texture(TextureSpec {
        key,
        view,
        bytes,
        stamp,
    }))
}

fn skip(watched: &os::watch::Watched, kept: bool) -> bool {
    watch_check::skips(watched, kept, watch_check::checking())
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
    let fill = |pool: &mut Pool, bound: &mut Vec<_>| add(stage, (memory, pool), device, bound);
    pool.all(fill, Pool::keep_bound)
}

fn add(
    stage: &Stage,
    (memory, pool): (&dyn GuestAccess, &mut Pool),
    (is_target, kept): Device<'_>,
    bound: &mut Vec<(u32, Bound)>,
) -> Result<(), Error> {
    let plan = &stage.module.resources;
    let words = |path: &WordPath, count: usize| words_at(path, &stage.user_data, memory, count);
    for buffer in &plan.buffers {
        let view = BufferView::from_words(fixed(&words(&buffer.location, 4)?));
        let mut bytes = read(Kind::Buffers, (memory, pool), view.address, view.bytes())?;
        // The program reads whole dwords, and a buffer needs at least one.
        bytes.resize(bytes.len().next_multiple_of(4).max(4), 0);
        bound.push((buffer.binding, Bound::Storage(bytes)));
    }
    for image in &plan.images {
        let count = if image.short_descriptor { 4 } else { 8 };
        let described = Texture::from_words(fixed(&words(&image.location, count)?));
        let is_target = is_target(described.address);
        let source = texture(&described, image.shape, (is_target, kept), (memory, pool))?;
        bound.push((image.binding, source));
    }
    for sampler in &plan.samplers {
        let described = Sampler::from_words(fixed(&words(&sampler.location, 4)?));
        let spec = samplers::sampler(&described)?;
        bound.push((sampler.binding, Bound::Sampler(spec)));
    }
    if let Some(binding) = plan.words_binding {
        let mut block = vec![0u8; plan.words.len() * 4];
        for planned in &plan.words {
            let word = words(&planned.location, 1)?;
            let at = planned.index as usize * 4;
            let slot = block.get_mut(at..at + 4);
            let (Some(slot), Some(word)) = (slot, word.first()) else {
                return Err(Error::Request("a draw word outside its block".to_owned()));
            };
            slot.copy_from_slice(&word.to_le_bytes());
        }
        bound.push((binding, Bound::Words(block)));
    }
    Ok(())
}
