//! Completion/discard before resource retirement, including errors and empty recordings.
use super::retirement::Retained;
use super::{DrawObjects, RenderDevice, objects, retirement};
use crate::model::Error;
use crate::services::batch_times;
use crate::services::flushes::{self, Flush};

/// Once the batch has ended: tells the write watch the guest ranges its draws stored to,
/// checks rectangle counts and answers every counted draw's (token, count), in record order.
pub(super) fn queries(draws: &[DrawObjects]) -> Result<Vec<(u64, Option<u64>)>, Error> {
    let stored: Vec<(u64, u64)> = draws
        .iter()
        .flat_map(|it| it.stored.iter().copied())
        .collect();
    os::watch::device_wrote(&stored);
    let mut counts = Vec::new();
    for objects in draws {
        if let Some(count) = &objects.rectangles {
            count.check()?;
        }
        if let Some(token) = objects.counted {
            let passed = objects.samples.as_ref().map(|it| it.count()).transpose()?;
            counts.push((token, passed));
        }
    }
    Ok(counts)
}

impl RenderDevice {
    /// Finishes the open batch; its counted draws' counts are kept for `count`.
    pub(super) fn end_batch(&mut self, why: Flush) -> Result<(), Error> {
        self.retire_sent()?;
        if !self.batch.is_open() {
            if !self.held.descriptors.needs_discard() {
                return Ok(());
            }
            // A refused draw may have allocated sets without recording any commands.
            if let Err(error) = retirement::discard(&self.context, self.commands.buffer) {
                self.retention.quarantine();
                return Err(error);
            }
            self.held.descriptors.discarded()?;
            self.held.descriptors.reset()?;
            self.held.memory.restart();
            return Ok(());
        }
        self.held.descriptors.submitted()?;
        // The batch's draws bind copies these uploads write (`stream_uploads.rs`).
        if let Err(error) = self.held.streams.send() {
            self.retention.quarantine();
            return Err(error);
        }
        // `Commands::submit` times its send and its wait as two phases.
        let (draws, finished, timing) = self.batch.finish(&self.context.device, &mut self.commands);
        let draws = Retained::new(draws, &self.retention);
        flushes::add(why, draws.len());
        if let Some(timing) = timing {
            crate::services::renderer::list_trace::batch(&timing);
            batch_times::add(why, timing);
        }
        let (context, buffer) = (&self.context, self.commands.buffer);
        let held = &mut *self.held;
        let (parts, memory, descriptors) =
            (&mut held.parts, &mut held.memory, &mut held.descriptors);
        let found = retirement::retire(
            &self.retention,
            draws,
            finished,
            |draws| queries(draws),
            || retirement::discard(context, buffer),
            |draws| {
                objects::release(draws, parts);
                memory.restart();
            },
            || {
                descriptors.completed()?;
                descriptors.reset()
            },
        )?;
        self.counts.finished(found);
        Ok(())
    }
}

impl Drop for RenderDevice {
    fn drop(&mut self) {
        let waited = |device: &mut Self| {
            device.retire_sent()?;
            device.held.unwaited.wait_all()
        };
        if self.retention.check().is_ok() && waited(self).is_err() {
            self.retention.quarantine();
        }
        // A recorded-but-unsubmitted batch must cease being executable before its draws or
        // pools are destroyed. Uncertain submitted work already quarantined every owner.
        if self.retention.check().is_ok()
            && retirement::discard(&self.context, self.commands.buffer).is_err()
        {
            self.retention.quarantine();
        }
    }
}
