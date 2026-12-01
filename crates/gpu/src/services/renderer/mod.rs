//! The device renderer: a draw packet's registers and guest memory become one draw on the
//! device. Targets come from the colour and depth registers, the pipeline from the decoded
//! state and the two guest programs, vertex data from the fetch shader's table, and each
//! stage's descriptor set from its resource plan. State that is not built is refused by name.

mod attributes;
mod bindings;
mod draw_log;
mod formats;
pub(crate) mod gfx10;
pub(crate) mod request;
mod samplers;
mod stages;
mod stencil;
mod targets;
pub(crate) mod textures;

use std::sync::Arc;

use os::GuestAccess;

use super::executor::Renderer;
use super::frame_dump;
use super::phases::{Phase, timed};
use super::platform::{Context, Presenter, RenderDevice};
use crate::constants::DRAW_LOG_ENV;
use crate::constants::registers::*;
use crate::model::gfx10::surfaces::Rendered;
use crate::model::{DisplayFormat, Draw, Error, Registers, SurfaceShape, pipeline_state};
use gfx10::htile::Cleared;
use request::{DrawRequest, StageRequest};
use targets::Targets;

pub(crate) struct DeviceRenderer {
    device: RenderDevice,
    /// The targets that PS5 draws have drawn into. A PS4 draw neither reads nor adds to them.
    rendered: Rendered,
    /// The PS5 depth surfaces with HTILE that a draw has cleared in full.
    cleared: Cleared,
    /// Whether the device has the property. Every module is told, the PS4's and the PS5's.
    preserves_special_floats: bool,
}

fn refuse<T>(what: impl Into<String>) -> Result<T, Error> {
    Err(Error::Unsupported(what.into()))
}

impl DeviceRenderer {
    pub fn create(context: &Arc<Context>) -> Result<Self, Error> {
        Ok(Self {
            device: RenderDevice::create(context)?,
            rendered: Rendered::default(),
            cleared: Cleared::default(),
            preserves_special_floats: context.supported.preserves_special_floats,
        })
    }

    /// Shows what was rendered into a display buffer; false when nothing was.
    pub fn present(
        &mut self,
        presenter: &mut Presenter,
        address: u64,
        shape: SurfaceShape,
    ) -> Result<bool, Error> {
        presenter.present_target(&mut self.device, address, shape)
    }

    /// A frame in progress, for the frame dump: every 8-bit colour target drawn into so far,
    /// as `submit-<n>-<address>.png`.
    pub fn dump_targets(&mut self, folder: &std::path::Path, submit: u64) -> Result<(), Error> {
        use ash::vk::Format;
        for spec in self.device.drawn_targets() {
            let format = match spec.format {
                Format::B8G8R8A8_UNORM | Format::B8G8R8A8_SRGB => DisplayFormat::Bgra8Srgb,
                Format::R8G8B8A8_UNORM | Format::R8G8B8A8_SRGB => DisplayFormat::Rgba8Srgb,
                _ => continue,
            };
            let (width, height) = (spec.width, spec.height);
            let Some(rows) = self.device.read_target(spec.address, width, height)? else {
                continue;
            };
            let shape = SurfaceShape {
                format,
                width,
                height,
                pitch: width,
            };
            let name = format!("submit-{submit:04}-{:x}", spec.address);
            frame_dump::write(folder, &name, &shape, &rows)?;
        }
        Ok(())
    }

    /// The draw in the device's terms; `None` when it has no target or its scissor leaves
    /// nothing to draw.
    fn request(
        &self,
        registers: &Registers,
        draw: &Draw,
        memory: &dyn GuestAccess,
    ) -> Result<Option<DrawRequest>, Error> {
        let Some(targets) = targets::targets(registers)? else {
            return Ok(None);
        };
        let Targets {
            color,
            depth,
            extent,
            depth_test,
            stencil,
        } = targets;
        let Some(viewport) = pipeline_state::viewport(registers) else {
            return refuse("a draw before any viewport was set");
        };
        let raster = pipeline_state::raster(registers);
        if raster.polygon_mode != 2 {
            return refuse(format!("polygon mode {} (not filled)", raster.polygon_mode));
        }
        let mut scissor = pipeline_state::scissor(registers);
        scissor.right = scissor.right.min(extent.width as i32);
        scissor.bottom = scissor.bottom.min(extent.height as i32);
        if scissor.right <= scissor.left || scissor.bottom <= scissor.top {
            return Ok(None);
        }
        let mut blend = pipeline_state::blend(registers, 0);
        if !blend.enabled {
            // The equation is not read: source * one + target * zero stands in for it.
            (blend.color, blend.alpha) = ((1, 0, 0), (1, 0, 0));
        }
        let (source, function, target) = blend.color;
        let (alpha_source, alpha_function, alpha_target) = blend.alpha;
        let preserves = self.preserves_special_floats;
        let programs = timed(Phase::Programs, || {
            stages::load(registers, preserves, memory)
        });
        let [vertex, pixel] = programs?;
        let is_target = |address: u64| self.device.has_target(address);
        timed(Phase::Reads, || {
            Ok(Some(DrawRequest {
                color,
                depth,
                extent,
                stencil,
                streams: bindings::streams(&vertex, memory)?,
                indices: bindings::indices(draw, memory)?,
                topology: formats::topology(registers.get(PRIMITIVE_TYPE))?,
                count: draw.count,
                instances: draw.instances,
                vertex_offset: bindings::vertex_offset(&vertex)?,
                viewport,
                scissor,
                raster,
                blend,
                blend_factors: [
                    formats::blend_factor(source)?,
                    formats::blend_factor(target)?,
                    formats::blend_factor(alpha_source)?,
                    formats::blend_factor(alpha_target)?,
                ],
                blend_functions: [
                    formats::blend_function(function)?,
                    formats::blend_function(alpha_function)?,
                ],
                blend_constants: [0, 1, 2, 3]
                    .map(|index| f32::from_bits(registers.get(BLEND_CONSTANTS + index))),
                depth_test,
                vertex: StageRequest {
                    bound: bindings::bound(&vertex, memory, &is_target)?,
                    spirv: vertex.spirv,
                },
                geometry: None,
                pixel: Some(StageRequest {
                    bound: bindings::bound(&pixel, memory, &is_target)?,
                    spirv: pixel.spirv,
                }),
            }))
        })
    }
}

impl Renderer for DeviceRenderer {
    fn draw(
        &mut self,
        registers: &Registers,
        draw: &Draw,
        memory: &dyn GuestAccess,
    ) -> Result<(), Error> {
        let request = self.request(registers, draw, memory)?;
        if std::env::var_os(DRAW_LOG_ENV).is_some() {
            let line = request.as_ref().map(draw_log::line);
            let line = line.unwrap_or_else(|| "nothing: its scissor is empty".to_owned());
            eprintln!("draw log: {line}");
        }
        match request {
            Some(request) => self.device.draw(&request),
            None => Ok(()),
        }
    }
}
