//! The device renderer: a draw's registers and guest memory become one draw on the device
//! (targets, pipeline, vertex data and descriptor sets). Unbuilt state is refused by name.
mod attributes;
mod bindings;
mod bound;
mod color_order;
mod color_specs;
mod compute;
mod compute_dump;
mod compute_state;
mod compute_wave;
pub(crate) mod compute_wave_images;
mod draw_log;
mod draw_looks;
mod draw_words;
mod execution;
mod float_pairs;
mod formats;
pub(crate) mod gfx10;
mod kept_budget;
mod kept_tables;
mod look_batch;
mod module_key;
mod modules;
mod null_image;
mod pictures;
mod pool;
mod quad_list;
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
pub(crate) mod wave_time;
use super::executor::Renderer;
use super::measured::{Span, spent};
use super::phases::{Phase, timed};
use super::platform::{Context, RenderDevice};
use crate::constants::registers::*;
use crate::model::gfx10::surfaces::Rendered;
use crate::model::{Dispatch, Draw, Error, Registers, pipeline_state};
use float_pairs::FloatPairs;
use gfx10::htile::Cleared;
use modules::Modules;
use os::GuestAccess;
use pool::Pool;
use request::{ColorSpec, DrawRequest, StageRequest};
use std::sync::Arc;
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
    /// PS5 draws' bindless tables as the device keeps them (`kept_tables.rs`).
    tables: kept_tables::KeptTables,
    /// The PS4's compute modules and the device's compute objects (`compute_state.rs`).
    compute: compute_state::DispatchState,
    /// The guest program hash of the last dispatch, for the watch diagnostic.
    last_dispatch: u64,
    /// The watched guest qword as it was after the last draw or dispatch
    /// (`PSXRS_DIAG_WATCH`), so a change names the packet that made it.
    watch_last: Option<[u8; 8]>,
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
            tables: kept_tables::KeptTables::default(),
            compute: compute_state::DispatchState::new(Arc::clone(context)),
            last_dispatch: 0,
            watch_last: None,
        })
    }

    /// **Diagnostic** (`PSXRS_DIAG_WATCH`): reads the watched guest qword, and says when a
    /// draw or dispatch changed it — a guest pointer's writer (`docs/waves/M7.md` §20).
    fn watch_check(&mut self, memory: &dyn GuestAccess, what: &str) {
        let Some(address) = crate::services::write_watch::watched() else {
            return;
        };
        let mut now = [0u8; 8];
        if memory.read(address, &mut now).is_err() {
            return;
        }
        match self.watch_last {
            Some(last) if last != now => {
                let word = |bytes: [u8; 8]| u64::from_le_bytes(bytes);
                eprintln!(
                    "diag watch {address:#x}: {:#x} -> {:#x} after {what} (program {:016x})",
                    word(last),
                    word(now),
                    self.last_dispatch
                );
            }
            _ => {}
        }
        self.watch_last = Some(now);
    }

    /// The draw in the device's terms; `None` when it has no target or its scissor is empty.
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
            colors: color_targets,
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
        let drawn: Vec<u64> = color_targets
            .iter()
            .map(|(_, target)| target.address)
            .chain(depth.as_ref().map(|depth| depth.target.address))
            .collect();
        let modules = &mut self.modules;
        let programs = timed(Phase::Programs, || stages::load(registers, modules, memory));
        let [(vertex, vertex_words), (pixel, pixel_words)] = programs?;
        // A pixel program with no render-target export writes no colour: its target is there
        // for its store, not as an attachment, so the draw has no colour attachments at all.
        let mut colors = Vec::with_capacity(color_targets.len());
        if pixel.module.writes_color {
            for (index, target) in color_targets {
                // Each target's order moves its own write mask; target 0 may use the
                // float-pair blend.
                let mut blend = color_order::blend(registers, index);
                if index == 0 && target.format == float_pairs::FORMAT {
                    blend = float_pairs::blend::equation(registers, target.address)?;
                }
                colors.push(ColorSpec::new(index, target, blend)?);
            }
        }
        let is_target =
            |address: u64| drawn.contains(&address) || self.recorder.has_target(address);
        let kept = |key: &request::TextureKey| self.recorder.kept_texture(key);
        let device: bound::Device = (&is_target, &kept, &self.recorder.host_spans);
        timed(Phase::Reads, || {
            self.pool.draw_begins();
            let robust = self.recorder.robust_buffers();
            // One look for every range the draw will read, before any is read (cut 1).
            let (stages, pool) = ((&vertex, &pixel), &mut self.pool);
            spent(Span::FirstPasses, || {
                draw_looks::look_once(draw, stages, memory, (device, robust), pool)
            });
            let primitive = registers.get(PRIMITIVE_TYPE);
            let indices = || quad_list::indices(draw, memory, &mut self.pool, primitive);
            let (indices, ends, count) = spent(Span::Indices, indices)?;
            let offset = bindings::vertex_offset(&vertex)?;
            let reach = Reach::indexed(ends, offset, draw.instances);
            let pool = &mut self.pool;
            let streams = spent(Span::Streams, || {
                bindings::streams(&vertex, (memory, &mut *pool), &reach, robust)
            })?;
            // In the order the request's fields were refused before they were timed apart.
            let topology = formats::topology(primitive)?;
            let vertex_offset = reach.lowered(offset)?;
            let vertex_bound = spent(Span::Bindings, || {
                bindings::bound(&vertex, memory, device, &mut *pool)
            })?;
            let pixel_bound = spent(Span::Bindings, || {
                bindings::bound(&pixel, memory, device, pool)
            })?;
            Ok(Some(DrawRequest {
                colors,
                feedback: Vec::new(),
                depth_start: None,
                depth,
                extent,
                stencil,
                streams,
                indices,
                topology,
                count,
                instances: draw.instances,
                vertex_offset,
                viewport,
                scissor,
                raster,
                blend_constants: [0, 1, 2, 3]
                    .map(|index| f32::from_bits(registers.get(BLEND_CONSTANTS + index))),
                depth_test,
                vertex: StageRequest {
                    bound: vertex_bound,
                    spirv: vertex_words,
                },
                mesh: None,
                geometry: None,
                pixel: Some(StageRequest {
                    bound: pixel_bound,
                    spirv: pixel_words,
                }),
            }))
        })
    }
}
