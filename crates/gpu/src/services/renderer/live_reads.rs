//! The guest memory that draws not yet finished read as they run (`Bound::Guest`: the buffer
//! is the guest's own memory, imported, so the device reads it when the draw runs, not when
//! it is recorded). A write the host makes there before the draw has run would change what
//! the draw reads, so the draws finish first; a write anywhere else waits for nothing
//! (docs/waves/FPS-FL.md step 6). A dispatch, which the device runs in the queue's order,
//! needs the draws on the queue before it only when it stores where one of them reads
//! (docs/waves/FPS2-FL.md step 1). The ranges are whole bound buffers, so this errs towards
//! waiting; past `MOST` ranges every write waits, as all did before.

use std::collections::BTreeMap;

use super::recorder::Recorder;
use super::request::{Bound, DrawRequest};
use crate::model::Error;
use crate::services::flushes::Flush;
use crate::services::measured::dispatch_cost::before::Probe;

/// The most ranges kept apart.
const MOST: usize = 4096;

/// Guest ranges, merged where they overlap or touch.
#[derive(Default)]
struct Spans {
    /// By their first address, each with its end; no two overlap or touch.
    ranges: BTreeMap<u64, u64>,
    /// More ranges were added than are kept: any address may be in one.
    all: bool,
}

impl Spans {
    fn add(&mut self, address: u64, bytes: u64) {
        if self.all || bytes == 0 {
            return;
        }
        let (mut from, mut to) = (address, address.saturating_add(bytes));
        // The ranges it overlaps or touches become one with it.
        while let Some((&at, &end)) = self.ranges.range(..=to).next_back()
            && end >= from
        {
            if at <= from && to <= end {
                return;
            }
            self.ranges.remove(&at);
            (from, to) = (from.min(at), to.max(end));
        }
        self.ranges.insert(from, to);
        self.all = self.ranges.len() > MOST;
    }

    fn any(&self) -> bool {
        self.all || !self.ranges.is_empty()
    }

    /// Whether `range` (address, bytes; anywhere, for `None`) reaches one of them.
    fn reach(&self, range: Option<(u64, u64)>) -> bool {
        let Some((address, bytes)) = range else {
            return self.any();
        };
        let end = address.saturating_add(bytes.max(1));
        let before = self.ranges.range(..end).next_back();
        self.all || before.is_some_and(|(_, &to)| to > address)
    }
}

#[derive(Default)]
pub(super) struct LiveReads {
    /// What the draws not yet finished read.
    read: Spans,
    /// What those of them read that were recorded since the draws were last sent for a
    /// dispatch: the recorder may not have put them on the queue yet.
    unsent: Spans,
}

impl LiveReads {
    /// Adds the guest buffers the draw reads as it runs.
    pub fn note(&mut self, request: &DrawRequest) {
        let stages = [Some(&request.vertex), request.pixel.as_ref()];
        for (_, bound) in stages.into_iter().flatten().flat_map(|stage| &stage.bound) {
            if let Bound::Guest(range) = bound {
                self.reads(range.address, range.bytes);
            }
        }
    }

    /// A draw just recorded reads `bytes` at `address` as it runs.
    fn reads(&mut self, address: u64, bytes: u64) {
        self.read.add(address, bytes);
        self.unsent.add(address, bytes);
    }

    /// Whether a dispatch that stores to `stored` (address, bytes; anywhere, for `None`) must
    /// have the draws sent first: one recorded since they were last sent reads there. They
    /// count as sent once this says so. The ranges stay for the host's writes until the draws
    /// finish (`read_at`).
    pub fn unsent(&mut self, stored: Option<&[(u64, u64)]>) -> bool {
        let reached = match stored {
            None => self.unsent.any(),
            Some(stored) => stored.iter().any(|&range| self.unsent.reach(Some(range))),
        };
        if reached {
            self.unsent = Spans::default();
        }
        reached
    }

    /// Whether a host write of `written` (address, bytes; anywhere, for `None`) may change
    /// what one of the draws reads.
    pub fn read_at(&self, written: Option<(u64, u64)>) -> bool {
        self.read.reach(written)
    }

    /// The draws have finished.
    pub fn clear(&mut self) {
        *self = Self::default();
    }

    /// Before a dispatch that stores to `stored` is recorded: when a draw not sent yet reads
    /// there, the draws so far are sent, and the recording thread is waited for until it has
    /// submitted them, not the device. They stay marked for the host's writes.
    pub fn before_dispatch(
        &mut self,
        stored: Option<&[(u64, u64)]>,
        recorder: &Recorder,
    ) -> Result<(), Error> {
        let trace = std::cell::Cell::new(None);
        self.before_with(
            stored,
            || recorder.send_observed(Flush::LiveRead, |sent| trace.set(sent.clone())),
            || recorder.before_device(&trace.take()),
        )
    }

    fn before_with<S, D, E>(
        &mut self,
        stored: Option<&[(u64, u64)]>,
        send: impl FnOnce() -> Result<S, E>,
        device: impl FnOnce() -> Result<D, E>,
    ) -> Result<(), E> {
        let mut probe = Probe::start();
        let needed = self.unsent(stored);
        probe.checked(stored.is_some(), needed);
        if !needed {
            return Ok(());
        }
        let sent = send().map(drop);
        probe.sent(sent.is_ok());
        sent?;
        let access = device().map(drop);
        probe.device(access.is_ok());
        access
    }
}

/// What a dispatch calls before it is recorded, with where it stores (`before_dispatch`).
pub(crate) type Before<'a> = &'a mut dyn FnMut(Option<&[(u64, u64)]>) -> Result<(), Error>;
/// What a dispatch runs with: guest memory, the recorder and `Before`.
pub(super) type With<'a> = (&'a dyn os::GuestAccess, &'a Recorder, Before<'a>);

#[cfg(test)]
#[path = "tests/dispatch_cost.rs"]
mod dispatch_cost;
#[cfg(test)]
#[path = "tests/live_reads.rs"]
mod tests;
