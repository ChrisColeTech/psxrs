//! A dispatch's T# that is a colour target the device holds, as a draw's is
//! (`resource_textures.rs`): the device's image has what was drawn, its memory doesn't, so it is
//! bound as that image (`platform/render/stored_surfaces.rs`), sampled or stored to, with DCC
//! keys or without (the image holds the texels whatever the keys say), never read from memory.
//!
//! A sampled T# shows only levels something drew into or stored to; a stored one reaches its
//! first level, which then counts as drawn. A T# at a target's address that isn't it (another
//! size, format or swizzle), or one of a depth target, is refused by name, as a draw's is.
//! A T# read through DCC keys that is no drawn target is memory, taken as a draw takes it
//! (`texture_keys.rs`: keys that all say uncompressed, or all the clear code on one level).

use os::GuestAccess;
use shader::ImageShape;

use super::dispatch_images::{image_span, texture_span};
use super::resources::uncompressed;
use super::undrawn_levels::hold_zeros;
use crate::model::Error;
use crate::model::descriptors::Texture;
use crate::model::gfx10::descriptors::Image;
use crate::model::gfx10::surfaces::{Rendered, Target};

/// The targets drawn into when a dispatch starts: its T#s are looked up in these; and the
/// memory a T# read through DCC keys is read from (none: such a T# is refused).
#[derive(Default)]
pub(crate) struct Drawn<'a> {
    targets: Vec<Target>,
    memory: Option<&'a dyn GuestAccess>,
}

/// Where a dispatch's T# is: the texture as memory lays it out, all the bytes its surface
/// covers, the span it shows, and whether it is a drawn target.
pub(crate) type Placed = (Texture, u64, (u64, u64), bool);

impl Drawn<'_> {
    pub fn of(rendered: &Rendered) -> Drawn<'static> {
        Drawn {
            targets: rendered.targets().to_vec(),
            memory: None,
        }
    }

    /// The same targets, with the memory DCC keys are read from.
    pub fn reading(self, memory: &dyn GuestAccess) -> Drawn<'_> {
        Drawn {
            targets: self.targets,
            memory: Some(memory),
        }
    }

    fn at(&self, address: u64) -> Option<&Target> {
        self.targets.iter().find(|it| it.address == address)
    }

    fn drawn_levels(&self, address: u64) -> Vec<u32> {
        let found = self.targets.iter().filter(|it| it.address == address);
        found.map(|it| it.layout.level).collect()
    }

    /// `image_memory`, or a drawn target's: its memory without the keys, which only bound the
    /// dispatch's check (the image is bound, not memory).
    pub fn placed(&self, words: [u32; 8]) -> Result<Placed, Error> {
        let image = Image::from_words(words).map_err(Error::Unsupported)?;
        let at = image.texture.address;
        let Some(target) = self.at(at) else {
            let image = match self.memory {
                Some(memory) if image.keys != 0 => uncompressed(&image, memory)?,
                _ => image,
            };
            let (texture, bytes, span) = image_span(image)?;
            return Ok((texture, bytes, span, false));
        };
        if !image.is_read(target, true) {
            return Err(Error::Unsupported(format!(
                "a dispatch binds the render target at {at:#x}, {:?}, as a texture with the \
                 words {words:08x?}",
                target.layout
            )));
        }
        let mut plain = image;
        plain.keys = 0;
        let (texture, bytes, span) = texture_span(plain.in_memory().map_err(Error::Unsupported)?)?;
        Ok((texture, bytes, span, true))
    }

    /// Refuses a drawn target's binding that can't be its image: another image type than a
    /// plane (or one layer of one), or a level read (sampled, or read where it is stored to)
    /// that nothing drew into, whose texels are in memory and not in the image.
    pub fn check(
        &self,
        texture: &Texture,
        shape: ImageShape,
        (stores, reads): (bool, bool),
    ) -> Result<(), Error> {
        let at = texture.address;
        if !matches!(shape, ImageShape::Plane | ImageShape::Layers) {
            let text = format!("a dispatch binds the render target at {at:#x} as {shape:?}");
            return Err(Error::Unsupported(text));
        }
        let drawn = self.drawn_levels(at);
        let read = match stores {
            true => texture.base_level..=texture.base_level,
            false => texture.base_level..=texture.last_level,
        };
        let undrawn: Vec<u32> = read
            .filter(|level| reads && !drawn.contains(level))
            .collect();
        if undrawn.is_empty() {
            return Ok(());
        }
        // The console reads their memory: the image's zeros are that when memory says zeros.
        match (self.memory, self.at(at)) {
            (Some(memory), Some(target)) => hold_zeros(target, &undrawn, memory).map_err(|error| {
                Error::Unsupported(format!(
                    "a dispatch reads {undrawn:?} of the render target at {at:#x} (T# levels \
                     {}..={}, levels {drawn:?} were drawn): {error}",
                    texture.base_level, texture.last_level
                ))
            }),
            _ => Err(Error::Unsupported(format!(
                "a dispatch reads level {} of the render target at {at:#x}, which nothing drew \
                 into (levels {drawn:?} were drawn)",
                undrawn[0]
            ))),
        }
    }

    /// The target a store to `texture`'s first level makes drawn, when it wasn't: the surface's
    /// layout, at that level.
    pub fn stored_level(&self, texture: &Texture) -> Option<Target> {
        let (at, level) = (texture.address, texture.base_level);
        let known = self.at(at)?;
        if self.drawn_levels(at).contains(&level) {
            return None;
        }
        let mut layout = known.layout;
        layout.level = level;
        Some(Target {
            address: at,
            layout,
        })
    }
}

#[cfg(test)]
#[path = "tests/dispatch_targets.rs"]
mod tests;
