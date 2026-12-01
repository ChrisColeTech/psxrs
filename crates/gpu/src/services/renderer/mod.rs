//! The device renderer: a draw packet's registers and guest memory become one draw on the
//! device. Targets come from the colour and depth registers, the pipeline from the decoded
//! state and the two guest programs, vertex data from the fetch shader's table, and each
//! stage's descriptor set from its resource plan. State that is not built is refused by name.

mod bindings;
mod formats;
pub(crate) mod request;
mod stages;

use std::sync::Arc;

use os::GuestAccess;

use super::executor::Renderer;
use super::platform::{Context, RenderDevice};
use crate::constants::registers::*;
use crate::model::descriptors::depth_target;
use crate::model::{Draw, Error, Registers, draw_state, pipeline_state};
use request::{DepthSpec, DrawRequest, StageRequest, TargetSpec};

pub(crate) struct DeviceRenderer {
    device: RenderDevice,
}

fn refuse<T>(what: impl Into<String>) -> Result<T, Error> {
    Err(Error::Unsupported(what.into()))
}

impl DeviceRenderer {
    pub fn create(context: &Arc<Context>) -> Result<Self, Error> {
        Ok(Self {
            device: RenderDevice::create(context)?,
        })
    }

    /// What was rendered into a display buffer: `width` x `height` texels as tight rows of
    /// the target's own bytes (as guest memory would hold them); `None` when nothing was.
    pub fn read_surface(&mut self, surface: &os::Surface) -> Result<Option<Vec<u8>>, Error> {
        let (width, height) = (surface.width, surface.height);
        let rows = self.device.read_target(surface.address, width, height)?;
        if rows
            .as_ref()
            .is_some_and(|rows| rows.len() as u64 != u64::from(width) * u64::from(height) * 4)
        {
            return refuse(format!(
                "the {width} x {height} display buffer at {:#x} is larger than the target \
                 rendered there",
                surface.address
            ));
        }
        Ok(rows)
    }

    fn color(registers: &Registers) -> Result<TargetSpec, Error> {
        match registers.get(COLOR_CONTROL) >> 4 & 7 {
            1 => {}
            0 => return refuse("a draw with colour output off (depth only)"),
            mode => return refuse(format!("colour control mode {mode}")),
        }
        if (1..COLOR_TARGETS).any(|index| draw_state::color_target(registers, index).is_some()) {
            return refuse("more than one colour target");
        }
        let Some(target) = draw_state::color_target(registers, 0) else {
            return refuse("a draw without colour target 0");
        };
        Ok(TargetSpec {
            address: target.address,
            width: target.pitch,
            height: target.height,
            format: formats::color(&target)?,
        })
    }

    /// The draw in the device's terms; `None` when its scissor leaves nothing to draw.
    fn request(
        &self,
        registers: &Registers,
        draw: &Draw,
        memory: &dyn GuestAccess,
    ) -> Result<Option<DrawRequest>, Error> {
        let color = Self::color(registers)?;
        let mut depth_test = pipeline_state::depth_test(registers);
        if depth_test.stencil {
            return refuse("the stencil test");
        }
        let mut depth = None;
        match depth_target(registers) {
            Some(target) if depth_test.test || depth_test.write || target.clear.is_some() => {
                if (target.pitch, target.height) != (color.width, color.height) {
                    return refuse(format!(
                        "a {} x {} depth target under a {} x {} colour target",
                        target.pitch, target.height, color.width, color.height
                    ));
                }
                depth = Some(DepthSpec {
                    target: TargetSpec {
                        address: target.address,
                        width: target.pitch,
                        height: target.height,
                        format: formats::depth(target.format)?,
                    },
                    clear: target.clear,
                });
            }
            // Without a depth target the test passes and nothing is written.
            _ => (depth_test.test, depth_test.write) = (false, false),
        }
        let Some(viewport) = pipeline_state::viewport(registers) else {
            return refuse("a draw before any viewport was set");
        };
        let raster = pipeline_state::raster(registers);
        if raster.polygon_mode != 2 {
            return refuse(format!("polygon mode {} (not filled)", raster.polygon_mode));
        }
        if raster.depth_minus_one_to_one {
            return refuse("clip-space depth from -w to w");
        }
        if raster.clip_disabled {
            return refuse("a draw with clipping off");
        }
        let mut scissor = pipeline_state::scissor(registers);
        scissor.right = scissor.right.min(color.width as i32);
        scissor.bottom = scissor.bottom.min(color.height as i32);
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
        let [vertex, pixel] = stages::load(registers, memory)?;
        let is_target = |address: u64| self.device.has_target(address);
        Ok(Some(DrawRequest {
            color,
            depth,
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
            pixel: StageRequest {
                bound: bindings::bound(&pixel, memory, &is_target)?,
                spirv: pixel.spirv,
            },
        }))
    }
}

impl Renderer for DeviceRenderer {
    fn draw(
        &mut self,
        registers: &Registers,
        draw: &Draw,
        memory: &dyn GuestAccess,
    ) -> Result<(), Error> {
        match self.request(registers, draw, memory)? {
            Some(request) => self.device.draw(&request),
            None => Ok(()),
        }
    }
}
