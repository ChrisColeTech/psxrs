//! **Diagnostic, never for play** (docs/waves/DEV5-FL.md). With `PSXRS_DIAG_DRAW_RECORD`
//! naming a folder and `PSXRS_DIAG_DRAW_RECORD_PIXEL` a pixel program's hash, draws of that
//! program are written there as `<hash>-<n>.drec` (`formats/draw_record.rs`): the registers,
//! the draw, the guest memory its request reads (in whole pages; the request is built a
//! second time on memory that notes every read, `draw_record_noting.rs`), and each render
//! target it draws into or samples as the device holds it before the draw. A test replays it
//! through the same draw path (`draw_replay.rs`, `gpu/tests/diag_draw_record.rs`). An image a
//! dispatch stored to (`Bound::Stored`) lives only in the device and is not in the record: the
//! line printed for each record counts them. Nothing is written without the variables.

use os::GuestAccess;

use super::compute_record::{blobs, pages};
use super::draw_record_noting::Noting;
use super::request::{DrawRequest, TargetSpec};
use super::{DeviceRenderer, Draw, Error, Registers, Renderer};
use crate::constants::draw_record::DRAW_RECORD_EXTENSION;
use crate::formats::draw_record::{DrawRecord, TargetImage};
use crate::services::flushes::Flush;

#[path = "draw_record_targets.rs"]
mod targets;

#[path = "draw_record_chosen.rs"]
mod choice;
use choice::chosen;
pub(super) use choice::wanted;

impl DeviceRenderer {
    /// Writes record `index` of the draw `request` was made for, before it is queued. A
    /// record that can't be made is said so and the draw goes on.
    pub(super) fn record_draw(
        &mut self,
        index: u32,
        request: &DrawRequest,
        (registers, draw): (&Registers, &Draw),
        memory: &dyn GuestAccess,
    ) {
        let Some(chosen) = chosen() else { return };
        let name = format!("{:016x}-{index}.{DRAW_RECORD_EXTENSION}", chosen.pixel);
        let record = match self.draw_record(request, (registers, draw), memory) {
            Ok(record) => DrawRecord {
                pixel: chosen.pixel,
                number: index + 1,
                ..record
            },
            Err(error) => return eprintln!("draw record {name}: not made: {error}"),
        };
        let memory: usize = record.blobs.iter().map(|it| it.1.len()).sum();
        let texels: usize = record.targets.iter().map(|it| it.texels.len()).sum();
        let _ = std::fs::create_dir_all(&chosen.folder);
        let written = std::fs::write(chosen.folder.join(&name), record.to_bytes());
        let pixel = request.pixel.as_ref().map(targets::kinds);
        eprintln!(
            "draw record {name}: {memory} bytes of memory in {} blobs, {} targets ({texels} \
             bytes), {:?} x{}, extent {}x{}, depth {:?}, stencil {}; vertex binds {}; pixel \
             binds {}: {:?}",
            record.blobs.len(),
            record.targets.len(),
            request.topology,
            request.count,
            request.extent.width,
            request.extent.height,
            request.depth_test,
            request.stencil.is_some(),
            targets::kinds(&request.vertex),
            pixel.unwrap_or_default(),
            written.map_err(|it| it.to_string())
        );
        for target in &record.targets {
            eprintln!("draw record {name}: {}", targets::line(target, request));
        }
    }

    fn draw_record(
        &mut self,
        request: &DrawRequest,
        (registers, draw): (&Registers, &Draw),
        memory: &dyn GuestAccess,
    ) -> Result<DrawRecord, Error> {
        let noting = Noting::new(memory);
        // The first request's texture reads are not used again: each is read here.
        self.binds.now("a draw record")?.pool.forget_textures();
        let mut skip = crate::services::measured::dispatch_cost::shell::Outcome::NoTarget;
        if let Some(shell) = self.shell(registers, draw, &noting, &mut skip)? {
            let mut state = self.binds.now("a draw record")?;
            let again = super::binds::built(shell, &mut state, &noting)?;
            state.pool.keep_request(again);
        }
        let blobs = blobs(&pages(noting.ranges()), memory);
        // Every draw and dispatch before this one is done: the targets hold what it finds.
        Renderer::finish(self, Flush::TargetShown)?;
        let mut device = self.recorder.device()?;
        let mut images = Vec::new();
        for (address, plane, drawn) in targets::used(request) {
            let known: Option<(TargetSpec, bool)> = device.diag_target(address).or(drawn);
            let Some((spec, depth)) = known else { continue };
            let mut read = |stencil: bool| match device.diag_read_target(address, stencil) {
                Ok(Some((texels, _))) => texels,
                Ok(None) => Vec::new(),
                Err(error) => {
                    eprintln!("draw record: the target at {address:#x} not read: {error}");
                    Vec::new()
                }
            };
            let texels = read(false);
            let stencil = match depth && spec.has_stencil() {
                true => read(true),
                false => Vec::new(),
            };
            images.push(TargetImage {
                address,
                plane,
                width: spec.width,
                height: spec.height,
                format: spec.format.as_raw(),
                levels: spec.levels,
                layers: spec.layers,
                depth,
                drawn: drawn.is_some(),
                texels,
                stencil,
            });
        }
        Ok(DrawRecord {
            pixel: 0,
            number: 0,
            draw: *draw,
            registers: registers.words().to_vec(),
            targets: images,
            blobs,
        })
    }
}
