//! What the runs since the last retirement may write, kept per run as well as together
//! (docs/waves/WAIT-FL.md, the per-run retirement). Together (`Deref` to `Writes`) it answers
//! the cheap question, whether anything in flight reaches a host access; per run it answers
//! which run is the newest that does, so the host waits for that run's own place in the
//! queue and the runs after it stay in flight, the device fed. The queue runs every
//! submission in its order (`queue.rs`), so that run's end is every earlier writer's end too.

use std::collections::VecDeque;
use std::ops::Deref;

use super::Writes;

/// The newest run a host access must wait for.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Newest {
    /// The sent run at this place, oldest first.
    Sent(usize),
    /// The open run: it is sent and the stream retired whole.
    Open,
}

#[derive(Default)]
pub(crate) struct Planned {
    /// Every run's since the last retirement, told to the write watch then.
    all: Writes,
    /// The open run's.
    open: Writes,
    /// Each sent run's still in flight, oldest first, as the stream's `sent`.
    sent: VecDeque<Writes>,
    /// A run ended before the retirement and what it wrote could not be told (the page log
    /// overflowed): an access `all` reaches retires the whole stream, which tells it.
    untold: bool,
}

impl Deref for Planned {
    type Target = Writes;
    fn deref(&self) -> &Writes {
        &self.all
    }
}

impl Planned {
    /// A dispatch's writes in the open run: its ranges, or `None` for any memory.
    pub fn add(&mut self, ranges: Option<&[(u64, u64)]>) {
        self.all.add(ranges);
        self.open.add(ranges);
    }

    /// A lane dispatch's stored binding in the open run.
    pub fn stored(&mut self, address: u64, bytes: u64) {
        self.all.stored(address, bytes);
        self.open.stored(address, bytes);
    }

    /// A range the open run reads, or `None` for any memory.
    pub fn read(&mut self, range: Option<(u64, u64)>) {
        self.all.read(range);
        self.open.read(range);
    }

    /// A label or a copy the queue makes in the open run.
    pub fn queue(&mut self, address: u64, bytes: u64, value: Option<u32>) {
        self.all.queue(address, bytes, value);
        self.open.queue(address, bytes, value);
    }

    /// The open run was sent: its writes are the newest sent run's.
    pub fn sent_open(&mut self) {
        self.sent.push_back(std::mem::take(&mut self.open));
    }

    /// The oldest sent run ended and left the stream's `sent`; what it wrote stays in `all`
    /// for the retirement to tell.
    pub fn ended_oldest(&mut self) -> Option<Writes> {
        self.sent.pop_front()
    }

    /// What an ended run wrote was not told (`untold`).
    pub fn untold(&mut self) {
        self.untold = true;
    }

    /// The newest run that reaches a host access (`Writes::reaches`), and why; `None` when
    /// none does, the runs that did having ended and been told already.
    pub fn newest(&self, address: u64, length: u64, write: bool) -> Option<(Newest, &'static str)> {
        let reaches = |run: &Writes| run.reaches(address, length, write);
        if let Some(why) = reaches(&self.open) {
            return Some((Newest::Open, why));
        }
        let mut runs = self.sent.iter().enumerate().rev();
        let sent = runs.find_map(|(at, run)| Some((Newest::Sent(at), reaches(run)?)));
        let untold = || match self.untold {
            true => Some((Newest::Open, reaches(&self.all)?)),
            false => None,
        };
        sent.or_else(untold)
    }
}

#[cfg(test)]
#[path = "tests/wave_stream_planned.rs"]
mod tests;
