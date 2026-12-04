//! The device renderer: a draw's registers and guest memory become one draw on the device.
//! Targets come from the colour and depth registers, the pipeline from the state and the two
//! programs, vertex data and descriptor sets from the plans. Unbuilt state is refused by name.

mod attributes;
mod bindings;
mod bound;
mod draw_log;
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
mod recipe_count;
pub use recipe_count::take_recipe_counts;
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
use std::sync::Arc;

use os::GuestAccess;

use super::executor::Renderer;
use super::phases::{Phase, timed};
use super::platform::{Context, RenderDevice};
use crate::constants::registers::*;
use crate::model::gfx10::surfaces::Rendered;
use crate::model::{Draw, Error, Registers, pipeline_state};
use float_pairs::FloatPairs;
use gfx10::htile::Cleared;
use look_batch::LookBatch;
use modules::Modules;
use pool::Pool;
use request::{DrawRequest, StageRequest};
use targets::Targets;
use texture_reads::texture_watch;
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
    recipes: recipe_count::RecipeCount,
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
            recipes: recipe_count::RecipeCount::default(),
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
        let programs = timed(Phase::Programs, || {
            stages::load(registers, &mut self.modules, memory)
        });
        let [(vertex, vertex_words), (pixel, pixel_words)] = programs?;
        let is_target = |address: u64| self.recorder.has_target(address);
        let kept = |key: &request::TextureKey| self.recorder.kept_texture(key);
        let device: bound::Device = (&is_target, &kept);
        timed(Phase::Reads, || {
            self.pool.draw_begins();
            // One batched look for the ranges this pair of programs used last time (S7c-1).
            let programs = (Arc::as_ptr(&vertex.module), Arc::as_ptr(&pixel.module));
            let plan = self
                .pool
                .looks
                .begin((programs.0 as usize, programs.1 as usize));
            let streams = &self.pool.streams;
            let looks = LookBatch::since(
                &plan,
                |at| streams.since(at),
                |key, count| texture_watch::since(kept(key).as_ref(), count),
            );
            self.pool.looks.batch(memory, looks);
            let (indices, ends) = bindings::indices(draw, memory, &mut self.pool)?;
            let offset = bindings::vertex_offset(&vertex)?;
            let reach = Reach::indexed(ends, offset, draw.instances);
            let robust = self.recorder.robust_buffers();
            Ok(Some(DrawRequest {
                color,
                depth,
                extent,
                stencil,
                streams: bindings::streams(&vertex, (memory, &mut self.pool), &reach, robust)?,
                indices,
                topology: formats::topology(registers.get(PRIMITIVE_TYPE))?,
                count: draw.count,
                instances: draw.instances,
                vertex_offset: reach.lowered(offset)?,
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
                    bound: bindings::bound(&vertex, memory, device, &mut self.pool)?,
                    spirv: vertex_words,
                },
                geometry: None,
                pixel: Some(StageRequest {
                    bound: bindings::bound(&pixel, memory, device, &mut self.pool)?,
                    spirv: pixel_words,
                }),
            }))
        })
    }
}
