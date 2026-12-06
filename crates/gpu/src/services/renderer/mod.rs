//! The device renderer: a draw's registers and guest memory become one draw on the device
//! (targets, pipeline, vertex data and descriptor sets). Unbuilt state is refused by name.

mod attributes;
mod bindings;
mod bound;
mod draw_log;
mod draw_looks;
mod draw_words;
mod execution;
mod float_pairs;
mod formats;
pub(crate) mod gfx10;
mod look_batch;
mod module_key;
mod modules;
mod pictures;
mod pool;
mod read_plan;
mod recorder;
pub(crate) mod request;
mod samplers;
mod sources;
mod stages;
mod stencil;
mod targets;
mod texture_reads;
pub(crate) mod textures;
mod vertex_range;
use os::GuestAccess;
use std::sync::Arc;

use super::executor::Renderer;
use super::measured::{Span, spent};
use super::phases::{Phase, timed};
use super::platform::{Context, RenderDevice};
use crate::constants::registers::*;
use crate::model::gfx10::surfaces::Rendered;
use crate::model::{Draw, Error, Registers, pipeline_state};
use float_pairs::FloatPairs;
use gfx10::htile::Cleared;
use modules::Modules;
use pool::Pool;
use request::{DrawRequest, StageRequest};
use targets::Targets;
use vertex_range::Reach;

pub(crate) struct DeviceRenderer {
    /// The device, on the recorder's thread (`recorder.rs`).
    recorder: recorder::Recorder,
    /// The PS4 programs' modules, and then the PS5's.
    modules: Modules,
    gfx10_modules: gfx10::modules::Modules,
    float_pairs: FloatPairs,
    /// The targets that PS5 draws have drawn into. A PS4 draw neither reads nor adds to them.
    rendered: Rendered,
    /// The PS5 depth surfaces with HTILE that a draw has cleared in full.
    cleared: Cleared,
    /// Whether the device has the property. Every module is told, the PS4's and the PS5's.
    preserves_special_floats: bool,
    /// The buffers that PS4 draws read into, used again.
    pool: Pool,
}

fn refuse<T>(what: impl Into<String>) -> Result<T, Error> {
    Err(Error::Unsupported(what.into()))
}

impl DeviceRenderer {
    pub fn create(context: &Arc<Context>) -> Result<Self, Error> {
        Ok(Self {
            recorder: recorder::Recorder::new(RenderDevice::create(context)?)?,
            modules: Modules::new(context.supported.preserves_special_floats),
            gfx10_modules: gfx10::modules::Modules::default(),
            float_pairs: FloatPairs::new(context.format_features(float_pairs::FORMAT)),
            rendered: Rendered::default(),
            cleared: Cleared::default(),
            preserves_special_floats: context.supported.preserves_special_floats,
            pool: Pool::default(),
        })
    }

    /// The draw in the device's terms; `None` when it has no target or its scissor leaves
    /// nothing to draw.
    fn request(
        &mut self,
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
        if let Some(target) = color.filter(|it| it.format == float_pairs::FORMAT) {
            blend = float_pairs::blend::equation(registers, target.address)?;
        }
        if !blend.enabled {
            // The equation is not read: source * one + target * zero stands in for it.
            (blend.color, blend.alpha) = ((1, 0, 0), (1, 0, 0));
        }
        let (source, function, target) = blend.color;
        let (alpha_source, alpha_function, alpha_target) = blend.alpha;
        let modules = &mut self.modules;
        let programs = timed(Phase::Programs, || stages::load(registers, modules, memory));
        let [(vertex, vertex_words), (pixel, pixel_words)] = programs?;
        let is_target = |address: u64| self.recorder.has_target(address);
        let kept = |key: &request::TextureKey| self.recorder.kept_texture(key);
        let device: bound::Device = (&is_target, &kept);
        timed(Phase::Reads, || {
            self.pool.draw_begins();
            let robust = self.recorder.robust_buffers();
            // One look for every range the draw will read, before any is read (cut 1).
            let (stages, pool) = ((&vertex, &pixel), &mut self.pool);
            spent(Span::FirstPasses, || {
                draw_looks::look_once(draw, stages, memory, (device, robust), pool)
            });
            let indices = || bindings::indices(draw, memory, &mut self.pool);
            let (indices, ends) = spent(Span::Indices, indices)?;
            let offset = bindings::vertex_offset(&vertex)?;
            let reach = Reach::indexed(ends, offset, draw.instances);
            let pool = &mut self.pool;
            let streams = spent(Span::Streams, || {
                bindings::streams(&vertex, (memory, &mut *pool), &reach, robust)
            })?;
            // In the order the request's fields were refused before they were timed apart.
            let topology = formats::topology(registers.get(PRIMITIVE_TYPE))?;
            let vertex_offset = reach.lowered(offset)?;
            let blend_factors = [
                formats::blend_factor(source)?,
                formats::blend_factor(target)?,
                formats::blend_factor(alpha_source)?,
                formats::blend_factor(alpha_target)?,
            ];
            let blend_functions = [
                formats::blend_function(function)?,
                formats::blend_function(alpha_function)?,
            ];
            let vertex_bound = spent(Span::Bindings, || {
                bindings::bound(&vertex, memory, device, &mut *pool)
            })?;
            let pixel_bound = spent(Span::Bindings, || {
                bindings::bound(&pixel, memory, device, pool)
            })?;
            Ok(Some(DrawRequest {
                color,
                color_start: None,
                depth_start: None,
                depth,
                extent,
                stencil,
                streams,
                indices,
                topology,
                count: draw.count,
                instances: draw.instances,
                vertex_offset,
                viewport,
                scissor,
                raster,
                blend,
                blend_factors,
                blend_functions,
                blend_constants: [0, 1, 2, 3]
                    .map(|index| f32::from_bits(registers.get(BLEND_CONSTANTS + index))),
                depth_test,
                vertex: StageRequest {
                    bound: vertex_bound,
                    spirv: vertex_words,
                },
                mesh: false,
                geometry: None,
                pixel: Some(StageRequest {
                    bound: pixel_bound,
                    spirv: pixel_words,
                }),
            }))
        })
    }
}
