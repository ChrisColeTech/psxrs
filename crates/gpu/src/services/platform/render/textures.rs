//! The device images made from textures in guest memory, kept between draws. Each holds the
//! bytes it was made from, and every use compares them with what memory holds now: a title
//! that changes a texture gets a new image, and an unchanged one costs a read and a compare.
//! The compare is exact (a checksum could miss a change). A PS4 draw compares as it reads
//! (`renderer/texture_reads.rs`) and brings a `Kept` texture when every byte matched; other
//! draws bring `New` bytes, compared here.

use std::collections::HashMap;
use std::sync::Arc;

use ash::vk;
use os::watch::Stamp;

use super::kept_texture::KeptTexture;
use super::texture_limits::check;
use crate::constants::TEXTURE_CACHE_BYTES;
use crate::model::Error;
use crate::services::measured::{self, Compared};
use crate::services::platform::context::Context;
use crate::services::platform::resources::{Commands, HostBuffer, Image, Parts, layers};
use crate::services::renderer::request::{TextureBytes, TextureKey, TextureSpec};

struct Held {
    image: Arc<Image>,
    source: Arc<[u8]>,
    /// The write watch's look made before the read that gave `source` (READS.md (g)).
    stamp: Option<Stamp>,
    /// When it was last used, counted in uses.
    used: u64,
}

pub(super) struct Textures {
    held: HashMap<TextureKey, Held>,
    /// The source bytes of everything held, and the most they may be.
    bytes: u64,
    pub(super) limit: u64,
    uses: u64,
    /// The images made since `take_made`, and their memory.
    made: (usize, u64),
    commands: Commands,
    context: Arc<Context>,
}

/// Where a level starts in the staging buffer: a multiple of any element and of four.
const LEVEL_ALIGNMENT: usize = 16;

impl Textures {
    pub fn create(context: &Arc<Context>) -> Result<Self, Error> {
        Ok(Self {
            held: HashMap::new(),
            bytes: 0,
            limit: TEXTURE_CACHE_BYTES,
            uses: 0,
            made: (0, 0),
            commands: Commands::create(context)?,
            context: Arc::clone(context),
        })
    }

    /// The image held for `key` and the bytes it was made from. Changes nothing.
    pub fn kept(&self, key: &TextureKey) -> Option<KeptTexture> {
        self.held.get(key).map(|held| KeptTexture {
            image: Arc::clone(&held.image),
            source: Arc::clone(&held.source),
            stamp: held.stamp,
        })
    }

    /// The image of `texture`: a kept one, or made anew when there is none or its bytes have
    /// changed.
    pub fn image(&mut self, texture: &TextureSpec) -> Result<Arc<Image>, Error> {
        self.uses += 1;
        let (key, bytes) = match &texture.bytes {
            TextureBytes::Kept(kept) => return Ok(self.kept_image(texture, kept)),
            TextureBytes::New(bytes) => (&texture.key, bytes),
        };
        if let Some(held) = self.held.get_mut(key)
            && *held.source == **bytes
        {
            // The same bytes, read after this draw's look.
            held.stamp = texture.stamp;
            held.used = self.uses;
            measured::texture(key, bytes.len(), || Compared::Same);
            return Ok(Arc::clone(&held.image));
        }
        let kept = || Compared::different(self.held.contains_key(key));
        measured::texture(key, bytes.len(), kept);
        let image = Arc::new(self.upload(key, bytes)?);
        self.made.0 += 1;
        self.made.1 += image.bytes;
        let held = Held {
            image: Arc::clone(&image),
            source: Arc::from(bytes.as_slice()),
            stamp: texture.stamp,
            used: self.uses,
        };
        self.bytes += held.source.len() as u64;
        if let Some(old) = self.held.insert(*key, held) {
            self.bytes -= old.source.len() as u64;
        }
        self.make_room();
        Ok(image)
    }

    /// A kept image whose every byte this draw's read matched. Since the lookup, its entry
    /// may have been let go or replaced by a newer image: only the same image counts as a use,
    /// and an older one is never put back. The draw shares it either way.
    /// Its entry takes this draw's look, made before the read that matched its bytes.
    fn kept_image(&mut self, texture: &TextureSpec, kept: &KeptTexture) -> Arc<Image> {
        measured::texture(&texture.key, kept.source.len(), || Compared::Same);
        if let Some(held) = self.held.get_mut(&texture.key)
            && Arc::ptr_eq(&held.image, &kept.image)
        {
            held.stamp = texture.stamp;
            held.used = self.uses;
        }
        Arc::clone(&kept.image)
    }

    /// How many images were made since the last call, and their memory. A batch that shares
    /// one keeps it even when another has taken its place.
    pub fn take_made(&mut self) -> (usize, u64) {
        std::mem::take(&mut self.made)
    }

    /// Lets the longest unused go until the rest fit; a draw that still uses one shares it.
    fn make_room(&mut self) {
        while self.bytes > self.limit && self.held.len() > 1 {
            let oldest = self.held.iter().min_by_key(|(_, held)| held.used);
            let Some(key) = oldest.map(|(key, _)| *key) else {
                return;
            };
            if let Some(old) = self.held.remove(&key) {
                self.bytes -= old.source.len() as u64;
            }
        }
    }

    /// Detiles every level and copies it to a new image.
    fn upload(&mut self, key: &TextureKey, source: &[u8]) -> Result<Image, Error> {
        let surface = &key.surface;
        check(&self.context, key)?;
        let layout = surface.layout()?;
        let (mut bytes, mut regions) = (Vec::new(), Vec::new());
        let color = vk::ImageAspectFlags::COLOR;
        for (index, level) in (0..).zip(&layout.levels) {
            bytes.resize(bytes.len().next_multiple_of(LEVEL_ALIGNMENT), 0);
            let size = |whole: u32| (whole >> index).max(1);
            let place = layers(color).mip_level(index).layer_count(surface.layers);
            regions.push(
                vk::BufferImageCopy::default()
                    .buffer_offset(bytes.len() as u64)
                    .image_subresource(place)
                    .image_extent(vk::Extent3D {
                        width: size(surface.width),
                        height: size(surface.height),
                        depth: size(surface.depth),
                    }),
            );
            bytes.extend(surface.read_level(source, level, key.swizzle)?);
        }
        let parts = Parts {
            levels: surface.levels,
            layers: surface.layers,
            depth: key.volume.then_some(surface.depth),
        };
        let extent = vk::Extent2D {
            width: surface.width,
            height: surface.height,
        };
        let usage = vk::ImageUsageFlags::SAMPLED | vk::ImageUsageFlags::TRANSFER_DST;
        let mut image = Image::with_parts(&self.context, key.format, extent, parts, usage, color)?;
        let source = vk::BufferUsageFlags::TRANSFER_SRC;
        let mut staging = HostBuffer::create(&self.context, bytes.len() as u64, source)?;
        staging.bytes_mut()[..bytes.len()].copy_from_slice(&bytes);
        let device = &self.context.device;
        self.commands.run(None, None, |buffer| {
            let writing = vk::ImageLayout::TRANSFER_DST_OPTIMAL;
            image.transition(buffer, writing);
            // SAFETY: the staging buffer holds every region's tight rows, the image is in the
            // transfer layout and each region is one of its whole levels.
            unsafe {
                device.cmd_copy_buffer_to_image(
                    buffer,
                    staging.buffer,
                    image.image,
                    writing,
                    &regions,
                );
            }
            image.transition(buffer, vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL);
            Ok(())
        })?;
        Ok(image)
    }
}

#[cfg(test)]
#[path = "tests/kept_textures.rs"]
mod tests;
