//! The device side of a draw: render targets as host images keyed by guest address, and one
//! draw at a time recorded, submitted and waited for. Textures are kept between draws, and so
//! is the buffer each draw puts its data in; a draw's pipeline and descriptor sets are built
//! for it and released after it.

mod draw_memory;
mod objects;
mod parts;
mod pipeline;
mod record;
mod rectangles;
mod samples;
mod sets;
mod textures;

use std::collections::HashMap;
use std::sync::Arc;

use ash::vk;

use super::context::Context;
use super::resources::{Commands, HostBuffer, Image, layers};
use crate::model::Error;
use crate::services::phases::{Phase, timed};
use crate::services::renderer::request::{DrawRequest, TargetSpec};
use draw_memory::DrawMemory;
use objects::DrawObjects;
use samples::Samples;
use textures::Textures;

struct Target {
    spec: TargetSpec,
    image: Image,
    /// Nothing has drawn into it yet: its first use clears it.
    fresh: bool,
}

pub(crate) struct RenderDevice {
    targets: HashMap<u64, Target>,
    textures: Textures,
    memory: DrawMemory,
    commands: Commands,
    context: Arc<Context>,
}

impl RenderDevice {
    pub fn create(context: &Arc<Context>) -> Result<Self, Error> {
        Ok(Self {
            targets: HashMap::new(),
            textures: Textures::create(context)?,
            memory: DrawMemory::create(context),
            commands: Commands::create(context)?,
            context: Arc::clone(context),
        })
    }

    /// Whether a render target lives at this guest address.
    pub fn has_target(&self, address: u64) -> bool {
        self.targets.contains_key(&address)
    }

    /// The colour target at this address, when something was rendered into it.
    pub(in crate::services::platform) fn shown(&mut self, address: u64) -> Option<&mut Image> {
        let target = self.targets.get_mut(&address)?;
        let rendered = !target.fresh && target.image.aspect == vk::ImageAspectFlags::COLOR;
        rendered.then_some(&mut target.image)
    }

    /// The colour targets something has drawn into, in address order.
    pub fn drawn_targets(&self) -> Vec<TargetSpec> {
        let color = vk::ImageAspectFlags::COLOR;
        let drawn = self.targets.values();
        let drawn = drawn.filter(|target| !target.fresh && target.image.aspect == color);
        let mut specs: Vec<TargetSpec> = drawn.map(|target| target.spec).collect();
        specs.sort_by_key(|spec| spec.address);
        specs
    }

    /// Makes sure the target exists with this shape; a target whose shape changed is new.
    fn ensure(&mut self, spec: TargetSpec, depth: bool) -> Result<(), Error> {
        if self
            .targets
            .get(&spec.address)
            .is_some_and(|held| held.spec == spec)
        {
            return Ok(());
        }
        let (usage, aspect) = if depth {
            let stencil = match spec.has_stencil() {
                true => vk::ImageAspectFlags::STENCIL,
                false => vk::ImageAspectFlags::empty(),
            };
            (
                vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT | vk::ImageUsageFlags::SAMPLED,
                vk::ImageAspectFlags::DEPTH | stencil,
            )
        } else {
            (
                vk::ImageUsageFlags::COLOR_ATTACHMENT
                    | vk::ImageUsageFlags::SAMPLED
                    | vk::ImageUsageFlags::TRANSFER_SRC,
                vk::ImageAspectFlags::COLOR,
            )
        };
        let extent = vk::Extent2D {
            width: spec.width,
            height: spec.height,
        };
        let image = Image::create(&self.context, spec.format, extent, usage, aspect)?;
        let fresh = true;
        let target = Target { spec, image, fresh };
        self.targets.insert(spec.address, target);
        Ok(())
    }

    /// Executes one draw and waits for the device to finish it.
    pub fn draw(&mut self, request: &DrawRequest) -> Result<(), Error> {
        self.run(request, false).map(drop)
    }

    /// As `draw`, and answers how many samples passed its tests; `None` when the device can't
    /// count them exactly.
    pub fn draw_counting(&mut self, request: &DrawRequest) -> Result<Option<u64>, Error> {
        self.run(request, true)
    }

    fn run(&mut self, request: &DrawRequest, counting: bool) -> Result<Option<u64>, Error> {
        if let Some(color) = request.color {
            self.ensure(color, false)?;
        }
        if let Some(depth) = &request.depth {
            self.ensure(depth.target, true)?;
        }
        let (targets, textures, memory) = (&self.targets, &mut self.textures, &mut self.memory);
        let mut objects = DrawObjects::build(&self.context, request, targets, textures, memory)?;
        if counting {
            objects.samples = Samples::create(&self.context)?;
        }
        let (context, targets) = (Arc::clone(&self.context), &mut self.targets);
        let drawn = timed(Phase::Draws, || {
            self.commands.run(None, None, |buffer| {
                record::draw(&context.device, buffer, request, &objects, targets)
            })
        });
        let counted = match (&drawn, &objects.rectangles) {
            (Ok(()), Some(count)) => count.check(request),
            _ => Ok(()),
        };
        let passed = match (&drawn, &objects.samples) {
            (Ok(()), Some(samples)) => samples.count().map(Some),
            _ => Ok(None),
        };
        timed(Phase::Releases, || drop(objects));
        drawn.and(counted).and(passed)
    }

    /// The top-left `width` x `height` texels of the colour target at `address`, as tight rows
    /// of its own bytes; `None` when nothing was rendered there.
    pub fn read_target(
        &mut self,
        address: u64,
        width: u32,
        height: u32,
    ) -> Result<Option<Vec<u8>>, Error> {
        let Some(target) = self.targets.get_mut(&address) else {
            return Ok(None);
        };
        let color = vk::ImageAspectFlags::COLOR;
        if target.image.aspect != color || target.fresh {
            return Ok(None);
        }
        let extent = vk::Extent2D {
            width: width.min(target.spec.width),
            height: height.min(target.spec.height),
        };
        let bytes = u64::from(extent.width) * u64::from(extent.height) * 4;
        let staging = HostBuffer::read_back(&self.context, bytes)?;
        let (device, image) = (self.context.device.clone(), &mut target.image);
        self.commands.run(None, None, |buffer| {
            let reading = vk::ImageLayout::TRANSFER_SRC_OPTIMAL;
            image.transition(buffer, reading);
            let region = [vk::BufferImageCopy::default()
                .image_subresource(layers(color))
                .image_extent(extent.into())];
            // SAFETY: the image is in the transfer layout, the region is inside it, and the
            // staging buffer holds width x height four-byte texels.
            unsafe {
                device.cmd_copy_image_to_buffer(
                    buffer,
                    image.image,
                    reading,
                    staging.buffer,
                    &region,
                )
            };
            Ok(())
        })?;
        Ok(Some(staging.bytes()[..bytes as usize].to_vec()))
    }
}
