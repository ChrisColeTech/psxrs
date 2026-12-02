//! What each stage binds: its buffers, textures, samplers and draw words, by its resource
//! plan.

use os::GuestAccess;
use shader::{ImageShape, WordPath};

use super::bindings::{fixed, read};
use super::pool::Pool;
use super::request::{Bound, TextureSpec};
use super::stages::{Stage, words_at};
use super::{samplers, textures};
use crate::model::Error;
use crate::model::descriptors::{BufferView, Sampler, Texture};
use crate::model::texture_format::element;
use crate::services::measured::Kind;

/// The texture as a program that addresses it as `shape` reads it: the render target at its
/// address, or its bytes as guest memory holds them now (the device keeps what it made of
/// them and compares).
fn texture(
    texture: &Texture,
    shape: ImageShape,
    is_target: bool,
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
    let bytes = read(Kind::Textures, reading, key.address, count)?;
    Ok(Bound::Texture(TextureSpec { key, view, bytes }))
}

/// The stage's descriptor set by binding, as its resource plan lays it out. After an error,
/// the buffers read for it so far go back to the pool.
pub(super) fn bound(
    stage: &Stage,
    memory: &dyn GuestAccess,
    is_target: &dyn Fn(u64) -> bool,
    pool: &mut Pool,
) -> Result<Vec<(u32, Bound)>, Error> {
    let fill = |pool: &mut Pool, bound: &mut Vec<_>| add(stage, (memory, pool), is_target, bound);
    pool.all(fill, Pool::keep_bound)
}

fn add(
    stage: &Stage,
    (memory, pool): (&dyn GuestAccess, &mut Pool),
    is_target: &dyn Fn(u64) -> bool,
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
        let source = texture(&described, image.shape, is_target, (memory, pool))?;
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
