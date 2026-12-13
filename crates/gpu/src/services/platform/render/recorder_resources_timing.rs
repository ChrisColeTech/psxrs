//! One recorder thread carries a scalar choice through objects::build. No TLS borrow
//! spans an operation. No resource, descriptor pointer or request is stored here.
use std::cell::Cell;
use std::hash::{DefaultHasher, Hasher};
use std::time::Instant;

use super::REQUEST;
use crate::services::platform::render::sets::measure::{Measure, Part};
use crate::services::renderer::request::StageRequest;

thread_local! {
    static JOB: Cell<Option<Job>> = const { Cell::new(None) };
}

enum Job {
    Armed(Probe),
    Done(u64, u64, u64),
}

pub(super) struct Selection {
    seed: u64,
    serial: u64,
    ticket: Option<u8>,
}

impl Selection {
    pub(super) fn new(seed: u64) -> Self {
        Self {
            seed,
            serial: 0,
            ticket: None,
        }
    }

    pub(super) fn arm(&mut self, origin: Instant) {
        // One independently addressed byte per queued job, before knowing its outcome.
        self.serial += 1;
        let mut hash = DefaultHasher::new();
        hash.write_u64(self.seed);
        hash.write_u64(self.serial);
        self.choose(origin, hash.finish() as u8);
    }

    fn choose(&mut self, origin: Instant, ticket: u8) {
        self.ticket = (ticket < 32).then_some(ticket);
        if self.ticket.is_some() {
            let (part, skip, empty) = choice(ticket);
            let probe = Probe {
                serial: self.serial,
                origin,
                part,
                skip,
                empty,
                done: false,
            };
            JOB.set(Some(Job::Armed(probe)));
        }
    }

    pub(super) fn clear(&mut self) {
        if self.ticket.take().is_some() {
            JOB.set(None);
        }
    }

    pub(super) fn row(&mut self) -> Option<[u64; 10]> {
        let ticket = self.ticket.take()?;
        let (part, ordinal, empty) = choice(ticket);
        let (start, end, valid) = match JOB.take() {
            Some(Job::Done(id, a, b)) if id == self.serial => (a, b, 1),
            _ => (0, 0, 0), // Selected but no such operation. Never count as a zero-cost hit.
        };
        Some([
            self.serial,
            self.seed,
            ticket.into(),
            if empty { 0 } else { part as u64 + 1 },
            ordinal.into(),
            1,
            256,
            start,
            end,
            valid,
        ])
    }
}

// Ticket is an operation occurrence, vertex then pixel, NOT a Vulkan binding number.
// Each occurrence, including each of the two different controls, has probability 1/256.
fn choice(ticket: u8) -> (Part, u8, bool) {
    match ticket {
        0..=4 => (Part::Image, ticket, false),
        5..=9 => (Part::View, ticket - 5, false),
        10..=14 => (Part::TextureOwners, ticket - 10, false),
        15..=17 => (Part::Sampler, ticket - 15, false),
        18..=20 => (Part::SamplerOwner, ticket - 18, false),
        21..=22 => (Part::Update, ticket - 21, false),
        23..=29 => (Part::Guest, ticket - 23, false),
        30 => (Part::Image, 0, true),
        _ => (Part::Update, 0, true),
    }
}

pub(in crate::services::platform::render) struct Probe {
    serial: u64,
    origin: Instant,
    part: Part,
    skip: u8,
    empty: bool,
    done: bool,
}

#[inline]
pub(in crate::services::platform::render) fn probe(
    stages: [Option<&StageRequest>; 2],
) -> Option<Probe> {
    // Do not initialize configuration or access TLS when timed mapping is disabled.
    REQUEST.get()?.as_ref()?.seed?;
    if stages[0]?.bound.len() != 2 || stages[1]?.bound.len() != 14 {
        return None;
    }
    take()
}

fn take() -> Option<Probe> {
    match JOB.take()? {
        Job::Armed(probe) => Some(probe),
        done @ Job::Done(..) => {
            JOB.set(Some(done));
            None
        }
    }
}

impl Measure for Probe {
    fn measure<T>(&mut self, part: Part, operation: impl FnOnce() -> T) -> T {
        if !self.done && self.part == part {
            if self.skip != 0 {
                self.skip -= 1;
            } else {
                self.done = true;
                if self.empty {
                    self.bracket(|| ());
                } else {
                    return self.bracket(operation);
                }
            }
        }
        operation()
    }
}

impl Probe {
    #[inline(always)]
    fn bracket<T>(&self, operation: impl FnOnce() -> T) -> T {
        let start = self.origin.elapsed().as_nanos() as u64;
        let result = operation();
        let end = self.origin.elapsed().as_nanos() as u64;
        JOB.set(Some(Job::Done(self.serial, start, end)));
        result
    }
}

#[cfg(test)]
#[path = "tests/recorder_resources_timing.rs"]
mod tests;
