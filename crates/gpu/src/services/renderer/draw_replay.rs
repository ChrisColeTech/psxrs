//! **Diagnostic, opt-in** (docs/waves/DEV5-FL.md): one recorded draw (`draw_record.rs`) run
//! again on a device of its own, through the renderer's own draw path: the record's targets
//! are made with the texels the game's device held (`platform/render/diag_write.rs`), its
//! guest memory is the caller's (the record's blobs), and the draw is requested, recorded and
//! finished as a title's is, alone in its batch, so a profiler sees one render pass a run.
//! The targets the draw draws into are put back before each run after the first, so every
//! run tests, blends with and samples the same texels.

use std::sync::Arc;
use std::time::{Duration, Instant};

use ash::vk;
use os::GuestAccess;

use super::request::{DepthSpec, TargetSpec};
use super::{DeviceRenderer, Error, Registers, Renderer};
use crate::formats::draw_record::{DrawRecord, TargetImage};
use crate::services::batch_times::take_batch_times;
use crate::services::flushes::Flush;
use crate::services::platform::Context;

/// One run of a record's draw: the host's time from the request to the device's end, and the
/// device's own time for the batch when it measures one.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DrawRun {
    pub host: Duration,
    pub gpu: Option<Duration>,
}

/// What a record's runs gave: each run's times, and after the last one level 0 of each
/// target the draw draws into (its address, its colour or depth texels as tight rows).
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct DrawReplay {
    pub runs: Vec<DrawRun>,
    pub drawn: Vec<(u64, Vec<u8>)>,
}

fn spec(image: &TargetImage) -> TargetSpec {
    TargetSpec {
        address: image.address,
        width: image.width,
        height: image.height,
        format: vk::Format::from_raw(image.format),
        levels: image.levels,
        level: 0,
        layers: image.layers,
        layer: 0,
    }
}

/// Makes the target `image` on the renderer's device with its texels, and has the renderer
/// know it as one drawn before, so a texture at its address (or at its stencil plane) reads it.
fn seed(renderer: &mut DeviceRenderer, image: &TargetImage) -> Result<(), Error> {
    let spec = spec(image);
    let (texels, stencil) = (&image.texels, &image.stencil);
    (renderer.recorder.device()?).diag_write_target(spec, image.depth, texels, stencil)?;
    let mut depth = DepthSpec::new(spec);
    depth.stencil_plane = (image.plane != 0).then_some(image.plane);
    let depth = image.depth.then_some(&depth);
    renderer.recorder.targets.note_made(image.address, depth);
    Ok(())
}

/// Runs `record`'s draw `repeat` times on the selected device, reading guest memory from
/// `memory` (which must hold the record's blobs at their addresses). A run is `burst` draws
/// one after another in one batch (at least one), the drawn targets put back only before
/// the first: an idle device runs a lone pass slower than a title's busy one does, so the
/// later passes of a burst are the ones to time, and only a burst of one leaves the
/// record's own picture.
pub fn execute_draw_record(
    record: &DrawRecord,
    memory: &dyn GuestAccess,
    (repeat, burst): (u32, u32),
) -> Result<DrawReplay, Error> {
    let context = Arc::new(Context::create_selected()?);
    let mut renderer = DeviceRenderer::create(&context, &None)?;
    let registers = Registers::from_words(&record.registers)?;
    for image in &record.targets {
        seed(&mut renderer, image)?;
    }
    let mut replay = DrawReplay::default();
    for run in 0..repeat {
        for image in record.targets.iter().filter(|it| run > 0 && it.drawn) {
            seed(&mut renderer, image)?;
        }
        take_batch_times();
        let started = Instant::now();
        for _ in 0..burst.max(1) {
            Renderer::draw(&mut renderer, &registers, &record.draw, memory)?;
        }
        Renderer::finish(&mut renderer, Flush::Wait)?;
        let host = started.elapsed();
        let batches = take_batch_times();
        let measured = batches.iter().filter(|it| it.measured > 0);
        let gpu = measured.map(|it| it.gpu).reduce(|sum, it| sum + it);
        replay.runs.push(DrawRun { host, gpu });
    }
    let mut device = renderer.recorder.device()?;
    for image in record.targets.iter().filter(|it| it.drawn) {
        if let Some((texels, _)) = device.diag_read_target(image.address, false)? {
            replay.drawn.push((image.address, texels));
        }
    }
    Ok(replay)
}
