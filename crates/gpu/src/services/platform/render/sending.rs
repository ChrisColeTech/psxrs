//! Ending a batch: submitted and left in flight (`send`), or submitted and waited for with
//! every batch before it (`end_batch`). A batch's draws are released, and its ring and
//! command buffer used again, only once its fence has signalled (`take_back`).

use super::RenderDevice;
use super::flight::Sent;
use super::objects;
use crate::model::Error;
use crate::services::batch_times;
use crate::services::flushes::{self, Flush};
use crate::services::phases::{Phase, timed, timed_uncounted};

impl RenderDevice {
    /// Refuses once a submission or a wait has failed.
    pub(super) fn check(&self) -> Result<(), Error> {
        self.commands.check()?;
        match self.flight.failed {
            false => Ok(()),
            true => Err(Error::Driver("an earlier submission failed".into())),
        }
    }

    /// Submits the open batch without waiting for it. The next draws go into the other
    /// command buffer and ring; when the batch before this one is still in flight, they wait
    /// for it first.
    pub fn send(&mut self, why: Flush) -> Result<(), Error> {
        self.check()?;
        if !self.batch.is_open() {
            return Ok(());
        }
        let draws = self.batch.end();
        flushes::add(why, draws.len());
        let sent = timed_uncounted(Phase::Batches, || self.commands.send(None, None));
        if let Err(error) = sent {
            // The device is idle after a failed submit, and nothing it held is used again.
            self.flight.failed = true;
            objects::release(draws, &mut self.held.parts);
            self.held.memory.restart();
            return Err(error);
        }
        let spare = match self.flight.spare.take() {
            Some(spare) => Ok(spare),
            None => self.take_back().and_then(|()| {
                let spare = self.flight.spare.take();
                spare.ok_or_else(|| Error::Driver("no command buffer came back".into()))
            }),
        };
        let (commands, memory) = match spare {
            Ok(spare) => spare,
            // The batch was submitted: it is kept with the current buffer until its wait.
            Err(error) => {
                self.flight.failed = true;
                return Err(error);
            }
        };
        let commands = std::mem::replace(&mut self.commands, commands);
        let memory = std::mem::replace(&mut self.held.memory, memory);
        let sent = Sent {
            commands,
            memory,
            draws,
            why,
        };
        self.flight.add(sent)
    }

    /// Submits the open batch and waits for it and every batch in flight, then releases what
    /// they used. Answers a counted draw's samples; such a draw is its batch's only one.
    pub(super) fn end_batch(&mut self, why: Flush) -> Result<Option<u64>, Error> {
        let sent = self.send(why);
        let mut passed = Ok(None);
        while !self.flight.sent.is_empty() {
            let counted = self.take_back_counting();
            passed = match (passed, counted) {
                (Ok(_), Ok(found)) => Ok(found),
                (Err(error), _) | (Ok(_), Err(error)) => Err(error),
            };
        }
        sent.and(passed)
    }

    /// Waits for the oldest batch in flight and takes back what it used.
    fn take_back(&mut self) -> Result<(), Error> {
        self.take_back_counting().map(drop)
    }

    fn take_back_counting(&mut self) -> Result<Option<u64>, Error> {
        let Some(mut sent) = self.flight.oldest()? else {
            return Ok(None);
        };
        let finished = timed(Phase::Batches, || sent.commands.wait_sent());
        let timing = sent.commands.take_timing();
        if let Some(timing) = timing {
            batch_times::add(sent.why, timing);
        }
        #[cfg(test)]
        self.batch.timed.extend(timing);
        let mut passed = Ok(None);
        if finished.is_ok() {
            for objects in &sent.draws {
                if let Some(count) = &objects.rectangles {
                    passed = passed.and_then(|found| count.check().map(|()| found));
                }
                if let Some(samples) = &objects.samples {
                    passed = passed.and_then(|_| samples.count().map(Some));
                }
            }
        } else {
            self.flight.failed = true;
        }
        let Sent {
            commands,
            mut memory,
            draws,
            ..
        } = sent;
        objects::release(draws, &mut self.held.parts);
        // Nothing uses its places any more: the batch has finished, even when it failed.
        memory.restart();
        self.flight.spare = Some((commands, memory));
        finished.and(passed)
    }
}
