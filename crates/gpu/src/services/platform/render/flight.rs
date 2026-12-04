//! One pending slot plus the active recording slot: never a third allocation.
use super::descriptor_arena::DescriptorArena;
use super::draw_memory::DrawMemory;
use super::slots::Slots;
use super::{DrawObjects, RenderDevice, objects, retirement};
use crate::model::Error;
use crate::services::completion::Done;
use crate::services::flushes::{self, Flush};
use crate::services::phases::{Phase, timed, timed_uncounted};
use crate::services::platform::{context::Context, resources::Commands};
use std::sync::Arc;

pub(super) struct Slot {
    commands: Commands,
    memory: DrawMemory,
    descriptors: DescriptorArena,
    draws: Vec<DrawObjects>,
    why: Flush,
}

impl Slot {
    fn create(context: &Arc<Context>) -> Result<Self, Error> {
        Ok(Self {
            commands: Commands::create(context)?,
            memory: DrawMemory::create(context),
            descriptors: DescriptorArena::new(context),
            draws: Vec::new(),
            why: Flush::Full,
        })
    }
}

#[derive(Default)]
pub(super) struct Flight {
    slots: Slots<Slot>,
    latest: Option<Done>,
}

impl RenderDevice {
    #[cfg(test)]
    pub(super) fn overlap_counts(&self) -> (u64, u64, usize) {
        let first = self.held.descriptors.counts;
        let mut result = (first.created, first.destroyed, self.held.memory.made);
        if let Some(other) = self.flight.slots.other() {
            result.0 += other.descriptors.counts.created;
            result.1 += other.descriptors.counts.destroyed;
            result.2 += other.memory.made;
        }
        result
    }

    /// Only PS4 normal draws opt into full-batch overlap. Counted PS5 work stays synchronous.
    pub fn record_overlapped(
        &mut self,
        request: &crate::services::renderer::request::DrawRequest,
    ) -> Result<(), Error> {
        self.add(request, None)?;
        if self.batch.is_full() || self.held.memory.is_full() {
            self.send(Flush::Full)?;
        }
        Ok(())
    }

    pub fn send(&mut self, why: Flush) -> Result<Option<Done>, Error> {
        self.retention.check()?;
        self.commands.check()?;
        if !self.batch.is_open() {
            return Ok(self.flight.latest.clone());
        }
        // Allocate before submit; failure cannot strand a locally owned submitted batch.
        self.flight
            .slots
            .prepare(&self.retention, || Slot::create(&self.context))?;
        self.held.descriptors.submitted()?;
        let sent = timed_uncounted(Phase::Batches, || self.commands.send(None, None));
        let done = match sent {
            Ok(done) => done,
            Err(error) => {
                self.retention.quarantine();
                return Err(error);
            }
        };
        let done = super::query_completion::checked(done, &self.batch.draws, &self.retention);
        // Both slots may now be submitted. Retire only the oldest before reusing its storage.
        self.retire_sent()?;
        self.flight.slots.exchange(&self.retention, |spare| {
            std::mem::swap(&mut *self.commands, &mut spare.commands);
            std::mem::swap(&mut self.held.memory, &mut spare.memory);
            std::mem::swap(&mut self.held.descriptors, &mut spare.descriptors);
            spare.draws = self.batch.end();
            spare.why = why;
            flushes::add(why, spare.draws.len());
        })?;
        self.flight.latest = Some(done.clone());
        Ok(Some(done))
    }

    pub(super) fn retire_sent(&mut self) -> Result<(), Error> {
        self.flight.slots.retire(&self.retention, |slot| {
            let finished = timed(Phase::Batches, || slot.commands.wait_sent());
            finished?;
            let timing = slot.commands.take_timing();
            if let Some(timing) = timing {
                crate::services::batch_times::add(slot.why, timing);
            }
            #[cfg(test)]
            self.batch.timed.extend(timing);
            let queried = super::ending::queries(&slot.draws);
            retirement::discard(&self.context, slot.commands.buffer)?;
            objects::release(std::mem::take(&mut slot.draws), &mut self.held.parts);
            slot.memory.restart();
            let recycled = slot
                .descriptors
                .completed()
                .and_then(|()| slot.descriptors.reset());
            // Counted draws keep their counts whichever way their batch ended (P06).
            queried
                .map(|found| self.counts.finished(found))
                .and(recycled)
        })
    }
}
