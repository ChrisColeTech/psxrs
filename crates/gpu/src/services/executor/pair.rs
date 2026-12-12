//! A draw command buffer run with its constant command buffer.

use os::GuestAccess;

use super::constant_engine::Frame;
use super::deferred::Ordered;
use super::{Executor, Renderer, finished, remaining};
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
        self.more = more;
        let ran = self.run_pair(draw, pair, memory, renderer);
        self.more = false;
        ran
    }

    /// Runs a draw buffer with the constant buffer at `address`; one with no words is none.
    /// After an error, `take_remaining` lists what neither stream ran.
    pub fn run_pair(
        &mut self,
        draw: &[u32],
        (address, constant): (u64, Vec<u32>),
        memory: &dyn GuestAccess,
        renderer: &mut dyn Renderer,
    ) -> Result<(), Error> {
        if constant.is_empty() {
            return self.run(draw, memory, renderer);
        }
        self.stopped.clear();
        self.left.clear();
        self.device = renderer.device_writes();
        let ordered =
            Ordered::carrying(memory, self.pending.clone()).waiting_for(self.device.clone());
        let memory = &ordered;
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
        // The memory is this run's: no draw handed off reads it past here.
        let ran = ran.and(renderer.reads_done("a run's end"));
        let left = self.constants.end();
        if ran.is_err() {
            self.left = left;
        }
        let result = finished(ran, renderer, memory, self.more);
        self.carry(ordered);
        if result.is_err() {
            self.events.clear();
        }
        result
    }

    /// `operation`, measured.
    pub(super) fn measured(
        &mut self,
        opcode: u8,
        predicated: bool,
        body: &[u32],
        memory: &Ordered<'_>,
        renderer: &mut dyn Renderer,
    ) -> Result<(), Error> {
        let run = || self.operation(opcode, predicated, body, memory, renderer);
        measured::packet(opcode, body, run)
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
