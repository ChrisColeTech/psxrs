//! One PS4 draw in the device's terms (`DeviceRenderer::request`): its targets, programs,
//! bindings and geometry, read out of the registers and guest memory.

use os::GuestAccess;

use super::bindings;
use super::bound;
use super::color_order;
use super::draw_looks;
use super::draw_trace;
use super::float_pairs;
use super::formats;
use super::quad_list;
use super::request::{ColorSpec, DrawRequest, StageRequest};
use super::stages;
use super::targets;
use super::targets::Targets;
use super::vertex_range::Reach;
use super::{DeviceRenderer, refuse};
use crate::constants::registers::*;
use crate::model::{Draw, Error, Registers, pipeline_state};
use crate::services::measured::{Span, spent};
use crate::services::phases::{Phase, timed};

impl DeviceRenderer {
    /// The draw in the device's terms; `None` when it has no target or its scissor is empty.
    pub(super) fn request(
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
        // A developer's bisect (`PSXRS_DIAG_SKIP_VERTEX` / `_PIXEL`): leave a program's draws
        // out, to name the one a device hang is in.
        if crate::services::renderer::draw_trace::skipped((vertex.hash, pixel.hash)) {
            return refuse(format!(
                "a draw of programs {:016x} (vertex) and {:016x} (pixel), \
                 by PSXRS_DIAG_SKIP_VERTEX/_PIXEL",
                vertex.hash, pixel.hash
            ));
        }
        // The console has one Global Data Share. A draw that appends to the one a dispatch
        // bound reads and writes the same buffer (`DispatchState::gds_buffer`), and its
        // contents belong to the guest, never to a host zero.
        let needs_gds = vertex.module.gds.is_some() || pixel.module.gds.is_some();
        let gds = match needs_gds {
            true => Some(self.compute.gds_buffer()?),
            false => None,
        };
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
        let kept = |key: &super::request::TextureKey| self.recorder.kept_texture(key);
        let device: bound::Device = (&is_target, &kept, &self.recorder.host_spans, gds);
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
            let prepared = spent(Span::Indices, indices)?;
            // A developer's bisect (`PSXRS_DIAG_INDEX`): one window of a program's indices.
            let hashes = (vertex.hash, pixel.hash);
            if draw_trace::traced() {
                let (enable, address) = (
                    registers.get(PIXEL_INPUT_ENABLE),
                    registers.get(PIXEL_INPUT_ADDRESS),
                );
                let control = registers.get(crate::constants::registers::DEPTH_SHADER_CONTROL);
                eprintln!(
                    "draw trace pixel {:016x} inputs ENA {enable:#x} ADDR {address:#x} \
                     DB_SHADER_CONTROL {control:#x} extent {}x{} viewport {:?}",
                    pixel.hash, extent.width, extent.height, viewport
                );
            }
            let (indices, ends, count) = super::index_window::narrowed(hashes, prepared);
            if super::index_window::point_scissor(hashes) {
                scissor.right = scissor.left + 1;
                scissor.bottom = scissor.top + 1;
            }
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
            // A developer's bisect (`PSXRS_DIAG_REFUSE_OWN_DEPTH`): is sampling the attached
            // read-only depth the hang's cause? Refused here, at the request, so a survey can
            // leave the draw out.
            if crate::services::renderer::draw_trace::refuse_own_depth()
                && let Some(depth) = &depth
                && !depth_test.write
                && depth.clear.is_none()
            {
                let address = depth.target.address;
                let sampled = vertex_bound.iter().chain(&pixel_bound).any(|(_, bound)| {
                    matches!(bound, super::request::Bound::Target(at, _) if *at == address)
                });
                if sampled {
                    return refuse(format!(
                        "a draw that samples its own read-only depth at {address:#x} \
                         (PSXRS_DIAG_REFUSE_OWN_DEPTH)"
                    ));
                }
            }
            let state = (raster, depth_test, stencil);
            let (raster, depth_test, stencil) = super::draw_override::overridden(hashes, state);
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
                    trace: draw_trace::stage_trace(vertex.hash, &vertex.user_data),
                },
                mesh: None,
                geometry: None,
                pixel: Some(StageRequest {
                    bound: pixel_bound,
                    spirv: pixel_words,
                    trace: draw_trace::stage_trace(pixel.hash, &pixel.user_data),
                }),
            }))
        })
    }
}
