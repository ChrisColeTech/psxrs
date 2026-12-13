//! A draw command buffer run with its constant command buffer.

use os::GuestAccess;

use super::constant_engine::Frame;
use super::deferred::Ordered;
use super::{Executor, Renderer, Submission, finished, remaining};
use crate::model::Error;
use crate::services::measured::{self, Span, spent};

impl Executor {
    /// `run_pair`, for one buffer of a submission. With `more` of them to follow, what it drew
    /// is not sent at its end: the next buffer's draws go on in the same batch (and the same
    /// render pass, when they draw into the same targets), and the last buffer sends them. The
    /// console's command processor runs a submission's buffers one after another the same way.
    pub fn run_one(
        &mut self,
        draw: &[u32],
        (pair, more): ((u64, Vec<u32>), bool),
        memory: &dyn GuestAccess,
        renderer: &mut dyn Renderer,
    ) -> Result<(), Error> {
        let submission = self.begin_submission(memory, renderer);
        let ran = self.run_in(draw, (pair, more), &submission, renderer);
        self.end_submission(submission, renderer, ran)
    }

    /// `run_one` on the memory of the submission it is a buffer of (`submission.rs`).
    pub fn run_in(
        &mut self,
        draw: &[u32],
        (pair, more): ((u64, Vec<u32>), bool),
        memory: &Submission<'_>,
        renderer: &mut dyn Renderer,
    ) -> Result<(), Error> {
        self.more = more;
        let ran = self.run_pair_in(draw, pair, &memory.0, renderer);
        self.more = false;
        ran
    }

    /// Runs a draw buffer with the constant buffer at `address`; one with no words is none.
    /// After an error, `take_remaining` lists what neither stream ran.
    pub fn run_pair(
        &mut self,
        draw: &[u32],
        pair: (u64, Vec<u32>),
        memory: &dyn GuestAccess,
        renderer: &mut dyn Renderer,
    ) -> Result<(), Error> {
        let submission = self.begin_submission(memory, renderer);
        let ran = self.run_pair_in(draw, pair, &submission.0, renderer);
        self.end_submission(submission, renderer, ran)
    }

    fn run_pair_in(
        &mut self,
        draw: &[u32],
        (address, constant): (u64, Vec<u32>),
        memory: &Ordered<'_>,
        renderer: &mut dyn Renderer,
    ) -> Result<(), Error> {
        if constant.is_empty() {
            return self.run_ordered(draw, memory, renderer);
        }
        self.stopped.clear();
        self.left.clear();
        let ran = match self.constants.begin(address, constant) {
            Ok(()) => self
                .run_nested(draw, memory, renderer, 0)
                .and_then(|()| renderer.reads_done("the constant engine"))
                .and_then(|()| spent(Span::ConstantEngine, || self.constants.finish(memory))),
            Err(error) => {
                self.stopped.push((0, draw.to_vec(), 0));
                Err(error)
            }
        };
        let ran = self.last_reads(ran, renderer);
        let left = self.constants.end();
        if ran.is_err() {
            self.left = left;
        }
        finished(ran, renderer, memory, self.more)
    }

    /// `operation`, measured.
    pub(super) fn measured(
        &mut self,
        (opcode, header): (u8, u32),
        predicated: bool,
        body: &[u32],
        memory: &Ordered<'_>,
        renderer: &mut dyn Renderer,
    ) -> Result<(), Error> {
        // `PSXRS_DIAG_RETIRES=1`: a retirement the packet makes is counted under its name
        // (FLWIN-REF R12); one with a cause of its own keeps that.
        crate::services::platform::because_packet(Some(opcode));
        use crate::services::platform::release;
        if opcode == crate::constants::opcodes::RELEASE_MEMORY
            && release::enabled()
            && let Some((at, bytes)) = super::written::written(opcode, body)
        {
            release::begin(body[1], at, bytes, memory.deferred_at(at, bytes));
            release::coverage(header, body, memory.memory.release_snapshot(at));
        }
        let run = || self.operation(opcode, predicated, body, memory, renderer);
        let ran = measured::packet(opcode, body, run);
        crate::services::platform::because_packet(None);
        ran
    }

    /// Lists the packets that neither stream ran when the last run stopped, each stream's
    /// innermost buffer first, starting with the packet it stopped at. They are listed once.
    pub fn take_remaining(&mut self, memory: &dyn GuestAccess) -> Vec<String> {
        let mut lines = Vec::new();
        for (depth, words, at) in std::mem::take(&mut self.stopped) {
            let name = format!("draw stream, level {depth},");
            remaining::list(&mut lines, &name, (&words, at), depth, memory);
        }
        let levels = (0..).zip(std::mem::take(&mut self.left));
        let levels: Vec<(u32, Frame)> = levels.collect();
        for (depth, Frame { address, words, at }) in levels.into_iter().rev() {
            let name = format!("constant stream, level {depth} at {address:#x},");
            remaining::list(&mut lines, &name, (&words, at), depth, memory);
        }
        lines
    }
}
