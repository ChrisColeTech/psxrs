//! One pending slot plus the active recording slot: never a third allocation.
use super::descriptor_arena::DescriptorArena;
use super::draw_memory::DrawMemory;
use super::slots::Slots;
use super::{DrawObjects, RenderDevice, objects, retirement};
use crate::model::Error;
use crate::services::completion::Done;
use crate::services::flushes::{self, Flush};
use crate::services::phases::{Phase, timed};
use crate::services::platform::{context::Context, resources::Commands};
use std::sync::Arc;
#[path = "pass_dump.rs"]
mod pass_dump;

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
        for other in self.flight.slots.others() {
            result.0 += other.descriptors.counts.created;
            result.1 += other.descriptors.counts.destroyed;
            result.2 += other.memory.made;
        }
        result
    }

    /// Whether a batch was sent ahead and not yet retired: nothing has waited for it.
    #[cfg(test)]
    pub(crate) fn sent_unwaited(&self) -> bool {
        self.flight.slots.in_flight() > 0
    }

    /// Only PS4 normal draws opt into full-batch overlap. Counted PS5 work stays synchronous.
    pub fn record_overlapped(
        &mut self,
        request: &crate::services::renderer::request::DrawRequest,
    ) -> Result<(), Error> {
        let traced = crate::services::renderer::draw_trace::print(request);
        self.pass_dump(traced, request)?;
        let alone = crate::services::renderer::draw_trace::alone();
        // A traced draw alone also counts the samples it passed: its coverage.
        let counted = alone && crate::services::renderer::draw_trace::traced();
        let token = counted.then(|| self.counts.token());
        self.add(request, token)?;
        // A developer's bisect: every draw alone, waited for, so the trace's last number is
        // the draw a device hang is in.
        if alone {
            timed(Phase::BatchWaits, || self.finish(Flush::Alone))?;
            if let Some(token) = token {
                let samples = self.count(token);
                eprintln!("draw trace {traced}: finished, samples {samples:?}");
            }
            return Ok(());
        }
        if self.batch.is_full() || self.held.memory.is_full() {
            // A developer's switch: the batch is waited for rather than sent ahead, so no
            // submission runs while the next one records.
            if crate::services::renderer::draw_trace::batch_sync() {
                self.finish(Flush::Full)?;
            } else {
                self.send(Flush::Full)?;
            }
        }
        Ok(())
    }

    pub fn send(&mut self, why: Flush) -> Result<Option<Done>, Error> {
        // A developer's switch: no submission is sent ahead; it is waited for, and the caller
        // is told so (`PSXRS_DIAG_BATCH_SYNC`, `docs/waves/M7.md` §23).
        if crate::services::renderer::draw_trace::batch_sync() {
            self.finish(why)?;
            return Ok(None);
        }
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
        self.batch
            .pass
            .close(&self.context.device, self.commands.buffer);
        let sent = timed(Phase::Batches, || {
            self.held.streams.send()?;
            // Its submit, which MoltenVK encodes in, on the submit thread (REC-FL change 1).
            self.commands.send_ahead()
        });
        let done = match sent {
            Ok(done) => done,
            Err(error) => {
                self.retention.quarantine();
                return Err(error);
            }
        };
        let done = super::query_completion::checked(done, &self.batch.draws, &self.retention);
        // Slots whose batches are done are retired; the oldest is waited for only when every
        // slot is in flight (docs/waves/W3.md §3).
        self.retire_ready()?;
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

    /// Retires every batch in flight, waiting for each.
    pub(super) fn retire_sent(&mut self) -> Result<(), Error> {
        let (mut slots, retention) = (
            std::mem::take(&mut self.flight.slots),
            self.retention.clone(),
        );
        let retired = slots.retire_all(&retention, |slot| self.retire_slot(slot));
        self.flight.slots = slots;
        retired
    }

    /// Retires the batches already done, and the oldest when no slot is free.
    fn retire_ready(&mut self) -> Result<(), Error> {
        let (mut slots, retention) = (
            std::mem::take(&mut self.flight.slots),
            self.retention.clone(),
        );
        let done = |slot: &Slot| slot.commands.sent_done();
        let retired = slots.retire(&retention, done, |slot| self.retire_slot(slot));
        self.flight.slots = slots;
        retired
    }

    fn retire_slot(&mut self, slot: &mut Slot) -> Result<(), Error> {
        {
            let finished = timed(Phase::BatchWaits, || slot.commands.wait_sent());
            finished?;
            // A query pool is read and released only once the driver is done with it.
            if slot.draws.iter().any(DrawObjects::queries) {
                slot.commands.settle()?;
            }
            let timing = slot.commands.count_timing(slot.why, None);
            if let Some(timing) = timing {
                crate::services::renderer::list_trace::batch(&timing);
            }
            #[cfg(test)]
            self.batch.timed.extend(timing);
            let queried = super::ending::queries(&slot.draws);
            // Its command buffer is reset once settled; else by its next `begin`.
            if slot.commands.sent_done() {
                retirement::discard(&self.context, slot.commands.buffer)?;
            }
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
        }
    }
}
