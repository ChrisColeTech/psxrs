//! A submission's guest memory (`docs/waves/FLWIN-BIND.md`): one ordered view (`Ordered`:
//! put-off writes and wave runs before the host's accesses) for all of its buffers, so a
//! renderer that reads draws' memory on a thread of its own may go on reading across a
//! buffer's end. It waits for those reads once, at the submission's last buffer and its end.

use os::GuestAccess;

use super::deferred::Ordered;
use super::{Executor, Renderer};
use crate::model::Error;

/// The memory of one submission's runs (`Executor::run_in`), until `end_submission`.
pub struct Submission<'a>(pub(super) Ordered<'a>);

impl Executor {
    /// The ordered memory for a submission's buffers, waiting for `renderer`'s device work.
    pub fn begin_submission<'a>(
        &mut self,
        memory: &'a dyn GuestAccess,
        renderer: &dyn Renderer,
    ) -> Submission<'a> {
        self.device = renderer.device_writes();
        let ordered = Ordered::carrying(memory, self.pending.clone());
        Submission(ordered.waiting_for(self.device.clone()))
    }

    /// The submission's end, `ran` its result: no draw handed off reads its memory past here.
    /// The interrupts of the writes it landed are raised; after a failure, none are.
    pub fn end_submission(
        &mut self,
        submission: Submission<'_>,
        renderer: &mut dyn Renderer,
        ran: Result<(), Error>,
    ) -> Result<(), Error> {
        let result = ran.and(renderer.reads_done("a submission's end"));
        self.carry(submission.0);
        if result.is_err() {
            self.events.clear();
        }
        result
    }

    /// At the submission's last buffer, a run's result once the draws' reads are done: they
    /// may refuse a draw, which then stops the run.
    pub(super) fn last_reads(
        &self,
        ran: Result<(), Error>,
        renderer: &mut dyn Renderer,
    ) -> Result<(), Error> {
        match self.more {
            true => ran,
            false => ran.and(renderer.reads_done("a submission's end")),
        }
    }
}
