//! Textures uploaded together (lead, 2026-12-06): every new image of one call is detiled into
//! one staging buffer and copied by one submit, up to `TEXTURE_UPLOAD_CHUNK_BYTES` a submit,
//! where each used to be a submit and a wait of its own. A kept table's first use makes
//! thousands at once (`tables.rs`). Within a call, a texture of the same key and bytes as one
//! before it shares that one's image.

use std::sync::Arc;

use ash::vk;

use super::Textures;
use crate::constants::TEXTURE_UPLOAD_CHUNK_BYTES;
use crate::model::Error;
use crate::services::platform::render::texture_limits::check;
use crate::services::platform::resources::{HostBuffer, Image, Parts, layers};
use crate::services::renderer::request::{TextureKey, TextureSpec};

/// Where a level starts in the staging buffer: a multiple of any element and of four.
const LEVEL_ALIGNMENT: usize = 16;

/// An image waiting for its copy: the texture's index in the call, and its regions.
pub(super) struct Staged {
    index: usize,
    image: Image,
    regions: Vec<vk::BufferImageCopy>,
}

impl Textures {
    /// The image of each texture, in order: kept ones, and the rest made anew in chunks.
    pub fn images(&mut self, textures: &[&TextureSpec]) -> Result<Vec<Arc<Image>>, Error> {
        let mut found: Vec<Option<Arc<Image>>> = Vec::with_capacity(textures.len());
        let mut staged = Vec::new();
        let mut bytes = Vec::new();
        for (index, texture) in textures.iter().enumerate() {
            found.push(self.found(texture));
            if found[index].is_some() {
                continue;
            }
            let earlier = (staged.iter()).find(|it: &&Staged| {
                let other = textures[it.index];
                other.key == texture.key && other.bytes.bytes() == texture.bytes.bytes()
            });
            if earlier.is_some() {
                continue;
            }
            staged.push(self.stage(
                false,
                index,
                &texture.key,
                texture.bytes.bytes(),
                &mut bytes,
            )?);
            if bytes.len() >= TEXTURE_UPLOAD_CHUNK_BYTES {
                self.send(&mut staged, &mut bytes, textures, &mut found)?;
            }
        }
        self.send(&mut staged, &mut bytes, textures, &mut found)?;
        // A texture that repeats one made in this call takes its image.
        for index in 0..textures.len() {
            if found[index].is_some() {
                continue;
            }
            let texture = textures[index];
            let same = (0..index).find(|other| {
                let other = textures[*other];
                other.key == texture.key && other.bytes.bytes() == texture.bytes.bytes()
            });
            found[index] = same.and_then(|other| found[other].clone());
        }
        self.make_room();
        let made = found.into_iter().collect::<Option<Vec<_>>>();
        made.ok_or_else(|| Error::Driver("a texture upload made no image".into()))
    }

    /// A storage image of `texture`, made anew every time: a draw's program writes it, so no
    /// kept copy can be the one to bind, and its texels are not compared. It is left in
    /// `GENERAL` for the draw, and the caller reads it back and lets it go
    /// (`docs/waves/M7.md` §20).
    pub fn storage(&mut self, texture: &TextureSpec) -> Result<Image, Error> {
        let mut bytes = Vec::new();
        let mut staged = self.stage(true, 0, &texture.key, texture.bytes.bytes(), &mut bytes)?;
        let device = &self.context.device;
        let source = vk::BufferUsageFlags::TRANSFER_SRC;
        let mut staging = HostBuffer::create(&self.context, bytes.len() as u64, source)?;
        staging.bytes_mut()[..bytes.len()].copy_from_slice(&bytes);
        let mut images = [&mut staged];
        self.commands.run(None, None, |buffer| {
            let (writing, general) = (
                vk::ImageLayout::TRANSFER_DST_OPTIMAL,
                vk::ImageLayout::GENERAL,
            );
            for it in images.iter_mut() {
                it.image.transition(buffer, writing);
                // SAFETY: the staging buffer holds every region's tight rows, the image is in
                // the transfer layout and each region is one of its whole levels.
                unsafe {
                    device.cmd_copy_buffer_to_image(
                        buffer,
                        staging.buffer,
                        it.image.image,
                        writing,
                        &it.regions,
                    );
                }
                it.image.transition(buffer, general);
            }
            Ok(())
        })?;
        Ok(staged.image)
    }

    /// Detiles every level of `source` onto `bytes` and makes the image it is copied to. A
    /// storage image is made usable for a draw's store and read back (`textures.rs::storage`).
    pub(super) fn stage(
        &mut self,
        storage: bool,
        index: usize,
        key: &TextureKey,
        source: &[u8],
        bytes: &mut Vec<u8>,
    ) -> Result<Staged, Error> {
        let surface = &key.surface;
        check(&self.context, key)?;
        let layout = surface.layout()?;
        let mut regions = Vec::new();
        let color = vk::ImageAspectFlags::COLOR;
        for (level_index, level) in (0..).zip(&layout.levels) {
            bytes.resize(bytes.len().next_multiple_of(LEVEL_ALIGNMENT), 0);
            let size = |whole: u32| (whole >> level_index).max(1);
            let place = layers(color)
                .mip_level(level_index)
                .layer_count(surface.layers);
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
            line: key.line,
            views: &[],
        };
        let extent = vk::Extent2D {
            width: surface.width,
            height: surface.height,
        };
        let usage = match storage {
            false => vk::ImageUsageFlags::SAMPLED | vk::ImageUsageFlags::TRANSFER_DST,
            // A draw's program writes it and the caller reads it back (`textures.rs::storage`).
            true => {
                vk::ImageUsageFlags::SAMPLED
                    | vk::ImageUsageFlags::STORAGE
                    | vk::ImageUsageFlags::TRANSFER_DST
                    | vk::ImageUsageFlags::TRANSFER_SRC
            }
        };
        let shape = (key.format, extent, parts);
        let blocks = Some(&self.blocks);
        let image = Image::with_parts_in(&self.context, shape, (usage, color), blocks)?;
        Ok(Staged {
            index,
            image,
            regions,
        })
    }

    /// Copies the staged images' bytes with one submit and keeps them.
    fn send(
        &mut self,
        staged: &mut Vec<Staged>,
        bytes: &mut Vec<u8>,
        textures: &[&TextureSpec],
        found: &mut [Option<Arc<Image>>],
    ) -> Result<(), Error> {
        if staged.is_empty() {
            return Ok(());
        }
        let source = vk::BufferUsageFlags::TRANSFER_SRC;
        let mut staging = HostBuffer::create(&self.context, bytes.len() as u64, source)?;
        staging.bytes_mut()[..bytes.len()].copy_from_slice(bytes);
        let device = &self.context.device;
        let images = &mut *staged;
        self.commands.run(None, None, |buffer| {
            let writing = vk::ImageLayout::TRANSFER_DST_OPTIMAL;
            for it in images.iter_mut() {
                it.image.transition(buffer, writing);
                // SAFETY: the staging buffer holds every region's tight rows, the image is in
                // the transfer layout and each region is one of its whole levels.
                unsafe {
                    device.cmd_copy_buffer_to_image(
                        buffer,
                        staging.buffer,
                        it.image.image,
                        writing,
                        &it.regions,
                    );
                }
                it.image
                    .transition(buffer, vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL);
            }
            Ok(())
        })?;
        for it in staged.drain(..) {
            let image = Arc::new(it.image);
            self.hold(textures[it.index], &image);
            found[it.index] = Some(image);
        }
        bytes.clear();
        Ok(())
    }
}
