//! A lane-path dispatch (`shader::compile_lane`) recorded into the wave runner's command buffer
//! with the wave model's (`wave_batch.rs`) and not waited for, as shadPS4 records a dispatch
//! into the open command buffer (`vk_rasterizer.cpp:325-357`; docs/waves/L1-GFX7.md H1-H3):
//! its pipeline kept per module (`wave_lane_parts.rs`), a descriptor set of its own, each V#'s
//! range bound in place in the imported guest memory (`wave_memory.rs`), or, where the device
//! can't bind it there (an offset off the storage alignment, a range across two pieces, a
//! formatted load's padded binding), copied by the device into a scratch slot before it and,
//! when stored, back after it, in the queue's order. Its word block is a slot of a host ring.
//! One that is not deferred is waited for. A deferred image dispatch is submitted and not
//! waited for, so a later draw or target-part copy cannot pass it; the wave model's image
//! dispatches still run alone.

use std::time::Duration;

use ash::vk;
use os::sections::GuestSections;

use super::super::because;
use super::super::compute_images::image_kinds;
use super::batch::STORAGE;
use super::{WaveImages, WaveRunner};
use crate::model::Error;
use crate::services::platform::wave_stream::WaveStream;
pub(super) use parts::LaneParts;

#[path = "wave_lane_copies.rs"]
mod copies;
#[path = "wave_lane_kept.rs"]
mod kept;
#[path = "wave_lane_parts.rs"]
mod parts;
#[path = "wave_lane_places.rs"]
mod places;
#[path = "wave_lane_copy_plan.rs"]
mod plan;
#[path = "wave_lane_record.rs"]
mod record;

/// One buffer binding of a lane dispatch: its guest range, whether the module stores to it,
/// the bytes a formatted load's (or an empty range's) binding is padded to with zeros, and
/// the word that tells the module how far before `address` its binding starts, with the step
/// those bytes must come in (`ResourcePlan::offsets`, `FetchedWord::Start`).
pub(crate) struct LaneRange {
    pub binding: u32,
    pub address: u64,
    pub bytes: u64,
    pub stored: bool,
    pub padded: Option<u64>,
    pub before: Option<(u32, u64)>,
}

/// One dispatch of a lane module.
pub(crate) struct LaneDispatch<'a> {
    /// Names the module's pipeline across dispatches.
    pub key: u64,
    pub spirv: &'a [u32],
    pub groups: [u32; 3],
    pub ranges: &'a [LaneRange],
    /// The word block's binding and words.
    pub words: Option<(u32, &'a [u32])>,
    /// The GDS's binding and buffer.
    pub gds: Option<(u32, vk::Buffer)>,
    /// A cut module's group-memory binding and buffer (`group_memory.rs`).
    pub group: Option<(u32, vk::Buffer)>,
}

/// How a lane dispatch ran: its bindings in place and copied, and the device's time when it
/// was waited for.
#[derive(Debug)]
pub(crate) struct LaneRan {
    pub direct: u32,
    pub copied: u32,
    pub gpu: Option<Duration>,
}

impl WaveRunner {
    /// Records `run` over the guest's memory as `sections` holds it. One not `defer`red is
    /// waited for. A deferred image dispatch is submitted with no wait (`WaveStream::send`),
    /// so the queue orders what comes after it; a deferred one with no images stays in the
    /// open run. `Ok(Err)` names why the runner can't bind it (the dispatch goes to the wave
    /// model).
    pub fn run_lane(
        &mut self,
        run: &LaneDispatch<'_>,
        sections: &dyn GuestSections,
        (images, samplers): WaveImages<'_, '_>,
        defer: bool,
    ) -> Result<Result<LaneRan, String>, Error> {
        let alone = !defer || super::super::wave_program_times::wanted();
        if alone {
            because("lane alone");
            self.settle()?;
        }
        // Pieces whose memory moved go once nothing in flight uses them (the runs in flight
        // are waited for then, and only then); a lane module binds no page table, and new
        // pieces need no wait.
        let flight = std::sync::Arc::clone(&self.flight);
        self.memory.follow(sections, &mut || {
            because("memory moved");
            flight.retire().map(drop)
        })?;
        // Only the pieces its ranges reach: a lane module reads no other memory.
        for range in run.ranges {
            let bytes = range.padded.unwrap_or(range.bytes).max(range.bytes);
            self.memory.reach(range.address, bytes)?;
        }
        if self.lane.is_none() {
            self.lane = Some(LaneParts::create(&self.context)?);
        }
        self.free_parts()?;
        let mut kinds: Vec<_> = (run.ranges.iter())
            .map(|it| (it.binding, STORAGE, 1))
            .collect();
        let uniform = vk::DescriptorType::UNIFORM_BUFFER;
        kinds.extend(run.words.map(|(binding, _)| (binding, uniform, 1)));
        kinds.extend(run.gds.map(|(binding, _)| (binding, STORAGE, 1)));
        kinds.extend(run.group.map(|(binding, _)| (binding, STORAGE, 1)));
        kinds.extend(image_kinds(images, &[]));
        let sampler = vk::DescriptorType::SAMPLER;
        kinds.extend(samplers.iter().map(|it| (it.0, sampler, 1)));
        let words = run.words.map_or(0, |it| it.1.len());
        let mut set = None;
        // Eviction can change which ranges fit directly. Plan and record against one map.
        self.straddles(run);
        for _ in 0..2 {
            let parts = self.parts()?;
            let (align, room) = (parts.storage_align(), parts.scratch_bytes());
            let copies = match self.copies(run, align) {
                Ok(copies) => copies,
                Err(text) => return Ok(Err(text)),
            };
            if copies > room {
                let text = format!("its copies' {copies} bytes, past the scratch ring's {room}");
                return Ok(Err(text));
            }
            let parts = self.parts()?;
            let key = (run.key, kinds.clone());
            if !parts.pipelines.contains_key(&key) {
                let spirv = super::super::wave_swap::swapped(run.spirv);
                let objects = self.bank.take(&spirv, &kinds)?;
                self.parts()?.pipelines.insert(key.clone(), objects);
            }
            let parts = self.parts()?;
            let layout = parts.pipelines.get(&key).map(|it| it.set_layout);
            let layout = layout.ok_or_else(|| Error::Driver("a pipeline was not kept".into()))?;
            let full = parts.full(copies, words);
            if full.is_none() {
                set = parts.set(layout);
            }
            if set.is_some() {
                break;
            }
            because(full.unwrap_or("lane sets full"));
            self.settle()?;
            self.free_parts()?;
        }
        let set =
            set.ok_or_else(|| Error::Driver("no lane descriptor set after a settle".into()))?;
        let ran = kept::recording(
            || flight.lock(),
            WaveStream::full,
            WaveStream::send,
            WaveStream::command,
            |stream, cmd| self.record(stream, cmd, run, (set, &kinds), (images, samplers)),
        )?;
        let gpu = match alone {
            true => {
                because("lane alone");
                let gpu = self.settle()?;
                super::super::wave_program_times::add("lane", run.key, run.groups, gpu);
                gpu
            }
            // Submitted before `dispatch_with` copies a stored target part back. A label
            // after it is recorded into the next run (`wave_queued.rs`), whose submit waits
            // for this one. No image: leave the open run for the dispatches and labels
            // still to come.
            false => {
                if !images.is_empty() {
                    self.send()?;
                }
                None
            }
        };
        Ok(Ok(LaneRan { gpu, ..ran }))
    }

    /// Frees the parts' sets and slots once no run that may use them is in flight.
    fn free_parts(&mut self) -> Result<(), Error> {
        let idle = !(self.flight.lock().as_ref()).is_some_and(|it| it.in_flight());
        match (idle, self.lane.as_mut()) {
            (true, Some(parts)) => parts.reset(),
            _ => Ok(()),
        }
    }

    fn parts(&mut self) -> Result<&mut LaneParts, Error> {
        let missing = || Error::Driver("the lane parts were not made".into());
        self.lane.as_mut().ok_or_else(missing)
    }
}
