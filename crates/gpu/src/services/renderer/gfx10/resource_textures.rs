//! PS5 texture bindings: exact rendered targets, or checked guest textures through the shared
//! write-watch path. Only the full-read fallback contributes texture-read counts and time.

#[path = "texture_keys.rs"]
mod texture_keys;

use os::GuestAccess;
use shader::ImageShape;

use crate::model::Error;
use crate::model::gfx10::descriptors::Image;
use crate::model::gfx10::stored_images::StoredImage;
use crate::model::gfx10::surfaces::Rendered;
use crate::services::gfx10_textures;
use crate::services::gfx10_times::{self, Part};
use crate::services::renderer::bound::Lookup;
use crate::services::renderer::pool::Pool;
use crate::services::renderer::request::{Bound, TextureSpec};
use crate::services::renderer::stages::within_limit;
use crate::services::renderer::texture_reads::texture_bytes;
use crate::services::renderer::texture_reads::texture_patch::texture_bytes_since;
use crate::services::renderer::texture_reads::texture_watch::watched_texture;
use crate::services::renderer::textures;

pub(super) fn bound(
    words: [u32; 8],
    shape: ImageShape,
    rendered: &Rendered,
    memory: &dyn GuestAccess,
    kept: Lookup<'_>,
) -> Result<Bound, Error> {
    let image = Image::from_words(words).map_err(Error::Unsupported)?;
    let at = image.texture.address;
    if let Some(stored) = rendered.stored.at(at) {
        return stored_bound(&image, shape, stored);
    }
    match rendered.at(at) {
        Some(_) if shape != ImageShape::Plane => Err(Error::Unsupported(format!(
            "the render target at {at:#x} read as {shape:?}"
        ))),
        Some(target) if image.is(target) => drawn(&image, rendered),
        Some(target) => Err(Error::Unsupported(format!(
            "the render target at {at:#x}, {:?}, as a texture with the words {words:08x?}",
            target.layout
        ))),
        None => in_memory(&image, shape, memory, kept),
    }
}

/// A target sampled through a T# that is it. The device's image holds only the levels drawn
/// into (or filled); one that nothing drew into holds what memory holds, which the image
/// doesn't, so a T# that shows one is refused by name.
fn drawn(image: &Image, rendered: &Rendered) -> Result<Bound, Error> {
    let (at, texture) = (image.texture.address, image.texture);
    let drawn = rendered.drawn_levels(at);
    match (texture.base_level..=texture.last_level).find(|level| !drawn.contains(level)) {
        None => Ok(Bound::Target(at, texture)),
        Some(level) => Err(Error::Unsupported(format!(
            "level {level} of the render target at {at:#x}, which nothing drew into, sampled \
             (levels {drawn:?} were drawn)"
        ))),
    }
}

/// The device's image of a dispatch's store, read as the texels it was stored as. Its guest
/// memory doesn't hold them (`Rendered`).
fn stored_bound(image: &Image, shape: ImageShape, stored: &StoredImage) -> Result<Bound, Error> {
    let texture = image.in_memory().map_err(Error::Unsupported)?;
    if let Some(reason) = stored.refuses(&texture) {
        return Err(Error::Unsupported(reason));
    }
    let (key, view) = textures::stored_key(&texture, shape, (false, false))?;
    Ok(Bound::Stored(key, view))
}

fn in_memory(
    image: &Image,
    shape: ImageShape,
    memory: &dyn GuestAccess,
    kept: Lookup<'_>,
) -> Result<Bound, Error> {
    let image = texture_keys::uncompressed(image, memory)?;
    let texture = image.in_memory().map_err(Error::Unsupported)?;
    let (key, view) = textures::texture(&texture, shape)?;
    let length = key.surface.layout()?.bytes;
    // A skip must satisfy the same full-range limit as the read it replaces. Checked::watch
    // retains target/HTILE exclusion; build::apart also checks this draw's own new targets.
    within_limit(key.address, length)?;
    let read = |kept, since| {
        gfx10_textures::read(key.address, length);
        let mut pool = Pool::default();
        let whole = |kept, pool: &mut Pool| {
            let compared = || texture_bytes(kept, (memory, pool), key.address, length);
            gfx10_times::read(Part::TextureReads, length, compared)
        };
        let at = (key.address, length);
        texture_bytes_since(kept, since, (memory, &mut pool), at, whole)
    };
    let (bytes, stamp) = watched_texture(kept(&key), memory, (key.address, length), read)?;
    Ok(Bound::Texture(TextureSpec {
        key,
        view,
        bytes,
        stamp,
    }))
}

#[cfg(test)]
#[path = "tests/resource_textures.rs"]
mod tests;
