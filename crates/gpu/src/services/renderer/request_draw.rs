//! One PS4 draw in the device's terms, the command thread's part (`docs/waves/FLWIN-BIND.md`):
//! its targets, fixed state and programs, read out of the registers and the programs' memory,
//! in a `Shell`. Its geometry and bindings are read by `request_reads.rs`, on the binding
//! thread or here. Everything from a register is taken here, at the draw's own packet.

use ash::vk;
use os::GuestAccess;

use super::color_order;
use super::draw_trace;
use super::float_pairs::{self, Sampled};
use super::formats;
use super::request::{ColorSpec, DrawRequest, StageRequest};
use super::stages::{self, Stage};
use super::targets;
use super::targets::Targets;
use super::{DeviceRenderer, refuse};
use crate::constants::registers::*;
use crate::model::{Draw, Error, Registers, pipeline_state};
use crate::services::phases::{Phase, timed};

/// A draw as the command thread leaves it: a request whose streams, indices and bindings are
/// still empty, its two stages, and what its reads need from its packet.
pub(super) struct Shell {
    pub request: DrawRequest,
    pub vertex: Stage,
    pub pixel: Stage,
    pub draw: Draw,
    pub primitive: u32,
    /// The draw's own targets, which a texture of it may sample.
    pub drawn: Vec<u64>,
    pub gds: Option<vk::Buffer>,
    /// The pixel input and depth-shader registers, when the draw trace prints them.
    pub traced: Option<[u32; 3]>,
    /// What the draw's textures over targets of two floats are checked against.
    pub sampled: Sampled,
    /// Its first pass, when the looks stage made it (`first_pass.rs`, FLWIN-REF L3).
    pub first: Option<super::first_pass::FirstPass>,
}

impl Shell {
    /// Whether a stage's program stores to an image: such a draw may write guest memory back,
    /// so it is made on the command thread (`execution.rs`).
    pub fn stores(&self) -> bool {
        let stored = |stage: &Stage| stage.module.resources.images.iter().any(|it| it.stored);
        stored(&self.vertex) || stored(&self.pixel)
    }
}

impl DeviceRenderer {
    /// The draw's shell; `None` when it has no target or its scissor is empty.
    pub(super) fn shell(
        &mut self,
        registers: &Registers,
        draw: &Draw,
        memory: &dyn GuestAccess,
    ) -> Result<Option<Shell>, Error> {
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
        let hashes = (vertex.hash, pixel.hash);
        if super::draw_trace::once::skipped(hashes) {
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
        let primitive = registers.get(PRIMITIVE_TYPE);
        let topology = formats::topology(primitive)?;
        if super::index_window::point_scissor(hashes) {
            scissor.right = scissor.left + 1;
            scissor.bottom = scissor.top + 1;
        }
        let traced = draw_trace::traced().then(|| {
            let inputs = [
                PIXEL_INPUT_ENABLE,
                PIXEL_INPUT_ADDRESS,
                DEPTH_SHADER_CONTROL,
            ];
            inputs.map(|register| registers.get(register))
        });
        let state = (raster, depth_test, stencil);
        let (raster, depth_test, stencil) = super::draw_override::overridden(hashes, state);
        let stage = |words, stage: &Stage| StageRequest {
            bound: Vec::new(),
            spirv: words,
            trace: draw_trace::stage_trace(stage.hash, &stage.user_data),
        };
        let request = DrawRequest {
            colors,
            feedback: Vec::new(),
            depth_start: None,
            depth,
            extent,
            stencil,
            streams: Vec::new(),
            indices: None,
            topology,
            count: 0,
            instances: draw.instances,
            vertex_offset: 0,
            viewport,
            scissor,
            raster,
            blend_constants: [0, 1, 2, 3]
                .map(|index| f32::from_bits(registers.get(BLEND_CONSTANTS + index))),
            depth_test,
            vertex: stage(vertex_words, &vertex),
            mesh: None,
            geometry: None,
            pixel: Some(stage(pixel_words, &pixel)),
        };
        let (pairs, modules) = (&mut self.float_pairs, &mut self.modules);
        let sampled = pairs.targets(&request, registers, modules, memory)?;
        Ok(Some(Shell {
            request,
            vertex,
            pixel,
            draw: *draw,
            primitive,
            drawn,
            gds,
            traced,
            sampled,
            first: None,
        }))
    }
}
