//! The device images made from textures in guest memory, kept between draws. Each holds the
//! bytes it was made from, and every use compares them with what memory holds now: a title
//! that changes a texture gets a new image, and an unchanged one costs a read and a compare.
//! The compare is exact (a checksum could miss a change) and costs a second copy in memory.

use std::collections::HashMap;
use std::sync::Arc;

use ash::vk;

use crate::constants::TEXTURE_CACHE_BYTES;
use crate::model::Error;
use crate::services::measured::{self, Compared};
use crate::services::platform::context::Context;
use crate::services::platform::resources::{Commands, HostBuffer, Image, Parts, layers};
use crate::services::renderer::request::{TextureKey, TextureSpec};

struct Held {
    image: Arc<Image>,
    source: Vec<u8>,
    /// When it was last used, counted in uses.
    used: u64,
}

pub(super) struct Textures {
    held: HashMap<TextureKey, Held>,
    /// The source bytes of everything held.
    bytes: u64,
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
            uses: 0,
            made: (0, 0),
            commands: Commands::create(context)?,
            context: Arc::clone(context),
        })
    }

    /// The image of `texture`, made anew when there is none or its bytes have changed.
    pub fn image(&mut self, texture: &TextureSpec) -> Result<Arc<Image>, Error> {
        self.uses += 1;
        if let Some(held) = self.held.get_mut(&texture.key)
            && held.source == texture.bytes
        {
            held.used = self.uses;
            measured::texture(&texture.key, texture.bytes.len(), || Compared::Same);
            return Ok(Arc::clone(&held.image));
        }
        let kept = || Compared::different(self.held.contains_key(&texture.key));
        measured::texture(&texture.key, texture.bytes.len(), kept);
        let image = Arc::new(self.upload(texture)?);
        self.made.0 += 1;
        self.made.1 += image.bytes;
        let held = Held {
            image: Arc::clone(&image),
            source: texture.bytes.clone(),
            used: self.uses,
        };
        self.bytes += held.source.len() as u64;
        if let Some(old) = self.held.insert(texture.key, held) {
            self.bytes -= old.source.len() as u64;
        }
        self.make_room();
        Ok(image)
    }

    /// How many images were made since the last call, and their memory. A batch that shares
    /// one keeps it even when another has taken its place.
    pub fn take_made(&mut self) -> (usize, u64) {
        std::mem::take(&mut self.made)
    }

    /// Lets the longest unused go until the rest fit; a draw that still uses one shares it.
    fn make_room(&mut self) {
        while self.bytes > TEXTURE_CACHE_BYTES && self.held.len() > 1 {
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
    fn upload(&mut self, texture: &TextureSpec) -> Result<Image, Error> {
        let (key, surface) = (&texture.key, &texture.key.surface);
        self.check(key)?;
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
            bytes.extend(surface.read_level(&texture.bytes, level, key.swizzle)?);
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

    /// Refuses an image the device cannot have: a format it does not sample, or a size past
    /// its limits.
    fn check(&self, key: &TextureKey) -> Result<(), Error> {
        let kind = match key.volume {
            true => vk::ImageType::TYPE_3D,
            false => vk::ImageType::TYPE_2D,
        };
        let usage = vk::ImageUsageFlags::SAMPLED | vk::ImageUsageFlags::TRANSFER_DST;
        // SAFETY: the physical device belongs to the live instance; the rest are values.
        let limits = unsafe {
            self.context
                .instance
                .get_physical_device_image_format_properties(
                    self.context.physical,
                    key.format,
                    kind,
                    vk::ImageTiling::OPTIMAL,
                    usage,
                    vk::ImageCreateFlags::empty(),
                )
        };
        let surface = &key.surface;
        let fits = limits.is_ok_and(|limits| {
            let most = limits.max_extent;
            surface.width <= most.width
                && surface.height <= most.height
                && surface.depth <= most.depth
                && surface.levels <= limits.max_mip_levels
                && surface.layers <= limits.max_array_layers
        });
        match fits {
            true => Ok(()),
            false => Err(Error::Unsupported(format!(
                "this device has no {:?} texture of {surface:?} (at {:#x})",
                key.format, key.address
            ))),
        }
    }
}
