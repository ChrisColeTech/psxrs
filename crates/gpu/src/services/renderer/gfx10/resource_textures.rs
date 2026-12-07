//! PS5 texture bindings: exact rendered targets, or checked guest textures through the shared
//! write-watch path. Only the full-read fallback contributes texture-read counts and time.

#[path = "texture_keys.rs"]
pub(super) mod texture_keys;

use os::GuestAccess;
use shader::ImageShape;

use crate::constants::tiling::{
    IMAGE_1D, IMAGE_1D_ARRAY, IMAGE_2D, IMAGE_2D_ARRAY, IMAGE_3D, IMAGE_CUBE,
};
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
    entry(words, (image, shape, false), rendered, (memory, kept))
}

/// A kept table's entry for a program that declares `shape` (`resource_tables.rs`), integer
/// texels as integers.
pub(super) fn table_entry(
    words: [u32; 8],
    shape: ImageShape,
    rendered: &Rendered,
    (memory, kept): (&dyn GuestAccess, Lookup<'_>),
) -> Result<Bound, Error> {
    let image = Image::from_words(words).map_err(Error::Unsupported)?;
    entry(words, (image, shape, true), rendered, (memory, kept))
}

/// The image type a T#'s kind is read as; none for multisampled images (types 14 and 15),
/// which no table's program type reads.
fn own_shape(image: &Image) -> Option<ImageShape> {
    match image.texture.kind {
        IMAGE_1D => Some(ImageShape::Line),
        IMAGE_1D_ARRAY => Some(ImageShape::LineLayers),
        IMAGE_2D => Some(ImageShape::Plane),
        IMAGE_3D => Some(ImageShape::Volume),
        IMAGE_CUBE | IMAGE_2D_ARRAY => Some(ImageShape::Layers),
        _ => None,
    }
}

/// Whether a T# is of another kind than the `shape` a program declares: no binding of that
/// type can read it, so it is the null image there by design (lead, 2026-12-06). A T# whose
/// kind can't be read is not: it is refused as its own kind would be.
pub(super) fn other_kind(words: [u32; 8], shape: ImageShape) -> bool {
    Image::from_words(words).is_ok_and(|image| own_shape(&image) != Some(shape))
}

/// Why a kept table's entry of the program's kind, as a texture in memory, has no view: for a
/// table's first sight, without reading memory (a target's own T# shows here as its memory's
/// reason). One of another kind has none by design and isn't named.
pub(super) fn entry_refused(words: [u32; 8], shape: ImageShape) -> Option<String> {
    let image = match Image::from_words(words) {
        Ok(image) => image,
        Err(reason) => return Some(reason),
    };
    if other_kind(words, shape) {
        return None;
    }
    let texture = match image.in_memory() {
        Ok(texture) => texture,
        Err(reason) => return Some(reason),
    };
    let made = textures::shaped(&texture, shape, (false, true));
    made.err().map(|error| error.to_string())
}

fn entry(
    words: [u32; 8],
    (image, shape, integers): (Image, ImageShape, bool),
    rendered: &Rendered,
    (memory, kept): (&dyn GuestAccess, Lookup<'_>),
) -> Result<Bound, Error> {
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
        // A kept table's entry in a target's or stored image's memory (a stencil plane, say)
        // is refused here, by name, and is owed (`resource_tables.rs`); a draw's own texture
        // is refused by the memory's check as it is read.
        None if integers => {
            // A stencil plane sampled: the device images a depth target with a view of its
            // depth plane only (`sets.rs` `target_key`), so no view reads the other.
            let plane = rendered.targets().iter().find(|it| it.layout.stencil == at);
            if let Some(depth) = plane.filter(|_| at != 0) {
                return Err(Error::Unsupported(format!(
                    "the stencil plane at {at:#x} of the depth target at {:#x} sampled through a \
                     T#: no stencil-aspect view of a target is made",
                    depth.address
                )));
            }
            let range = image.in_memory().ok().and_then(|it| {
                let bytes = it.surface().ok()?.layout().ok()?.bytes;
                Some((it.address, bytes))
            });
            if let Some((address, bytes)) = range {
                rendered
                    .check_memory(address, bytes)
                    .map_err(Error::Unsupported)?;
            }
            in_memory(&image, (shape, integers), memory, kept)
        }
        None => in_memory(&image, (shape, integers), memory, kept),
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
    (shape, integers): (ImageShape, bool),
    memory: &dyn GuestAccess,
    kept: Lookup<'_>,
) -> Result<Bound, Error> {
    let image = texture_keys::uncompressed(image, memory)?;
    let texture = image.in_memory().map_err(Error::Unsupported)?;
    let (key, view) = textures::shaped(&texture, shape, (false, integers))?;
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
