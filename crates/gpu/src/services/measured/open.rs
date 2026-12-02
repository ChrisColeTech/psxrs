//! The submit that is open on a thread: its totals, its timers, and what it has read so far.

use std::collections::{HashMap, HashSet};
use std::time::Duration;

use super::kinds::*;
use super::totals::Totals;
use crate::constants::{MEASURED_PLACES, MEASURED_WRITES};
use crate::services::renderer::request::TextureKey;

/// How many points of each kind there were.
type Counts = [u32; POINTS.len()];

/// Where a place's last read was.
pub(super) struct Last {
    points: Counts,
    writes: usize,
    repeated: bool,
}

/// What a submit read and used, and how many flips there were when it started.
#[derive(Default)]
pub(super) struct Seen {
    places: HashMap<Place, Last>,
    textures: HashSet<TextureKey>,
    flips: u64,
}

/// What a timer needs to go back to the one that it is in.
pub(crate) struct Frame {
    inside: Duration,
    outer: Option<Span>,
    /// What measuring had cost when the timer started.
    cost: Duration,
    /// The timer that started. A phase has none.
    span: Option<Span>,
}

pub(super) struct Open {
    pub totals: Totals,
    /// The time of the timers that have ended inside the current one, and of the tracking.
    inside: Duration,
    current: Option<Span>,
    before: Seen,
    seen: Seen,
    /// The different texture ranges, for finding the ones that overlap.
    ranges: Vec<(u64, u64)>,
    points: Counts,
    /// The ranges that the executor wrote, in order, up to a limit.
    writes: Vec<(u64, u64)>,
    all_writes: usize,
}

impl Open {
    pub fn new(before: Seen, flips: u64) -> Self {
        let seen = Seen {
            flips,
            ..Seen::default()
        };
        Self {
            totals: Totals::default(),
            inside: Duration::ZERO,
            current: None,
            before,
            seen,
            ranges: Vec::new(),
            points: Counts::default(),
            writes: Vec::new(),
            all_writes: 0,
        }
    }

    /// The submit, which took `all`, has ended.
    pub fn close(mut self, all: Duration) -> (Totals, Seen) {
        self.totals.submits += 1;
        self.totals.submitting += all;
        self.totals.rest += all.saturating_sub(self.inside);
        (self.totals, self.seen)
    }

    pub fn enter(&mut self, span: Option<Span>) -> Frame {
        if span == Some(Span::Packets) {
            self.point(Point::Buffer);
        }
        let outer = self.current;
        self.current = span.or(outer);
        Frame {
            inside: std::mem::take(&mut self.inside),
            outer,
            cost: self.totals.cost,
            span,
        }
    }

    /// The timer that `frame` started has ended, after `all`. Answers what measuring cost
    /// meanwhile.
    pub fn leave(&mut self, frame: Frame, all: Duration) -> Duration {
        let inside = std::mem::replace(&mut self.inside, frame.inside + all);
        let own = all.saturating_sub(inside);
        self.current = frame.outer;
        match frame.span {
            Some(span) => {
                let (count, total) = &mut self.totals.spans[span as usize];
                *count += 1;
                *total += own;
            }
            None => self.totals.phases += own,
        }
        self.totals.cost - frame.cost
    }

    pub fn tracked(&mut self, cost: Duration) {
        self.totals.cost += cost;
        self.inside += cost;
    }

    pub fn point(&mut self, point: Point) {
        self.points[point as usize] += 1;
        self.totals.points[point as usize] += 1;
    }

    pub fn write(&mut self, address: u64, bytes: u64) {
        self.point(write_point(self.current));
        self.all_writes += 1;
        match self.writes.len() < MEASURED_WRITES {
            true => self.writes.push((address, bytes)),
            false => self.totals.dropped[1] += 1,
        }
    }

    pub fn read(&mut self, place: Place, took: Duration) {
        let Place(kind, address, bytes) = place;
        let range = (address, bytes);
        let reads = &mut self.totals.reads[kind as usize];
        reads.all.add(bytes);
        reads.time += took;
        let now = Last {
            points: self.points,
            writes: self.all_writes,
            repeated: false,
        };
        let Some(last) = self.seen.places.get_mut(&place) else {
            if self.seen.places.len() == MEASURED_PLACES {
                self.totals.dropped[0] += 1;
                return;
            }
            reads.places += 1;
            if self.before.places.contains_key(&place) {
                reads.before.add(bytes);
                if self.before.flips != self.seen.flips {
                    reads.before_flip.add(bytes);
                }
            }
            if kind == Kind::Textures {
                if self.ranges.iter().any(|other| overlap(*other, range)) {
                    reads.overlapping.add(bytes);
                }
                self.ranges.push(range);
            }
            self.seen.places.insert(place, now);
            return;
        };
        reads.repeated += u64::from(!last.repeated);
        reads.again.add(bytes);
        let mut between = [false; POINTS.len()];
        for (index, passed) in between.iter_mut().enumerate() {
            *passed = last.points[index] != now.points[index];
            if *passed {
                reads.between[index].add(bytes);
            }
        }
        if !between[..FENCES_AND_WAITS].contains(&true) {
            if last.writes == now.writes {
                reads.no_write.add(bytes);
            }
            // A write that was dropped may have been anywhere.
            let dropped = now.writes > self.writes.len() && last.writes < now.writes;
            let mut since = self.writes.iter().skip(last.writes);
            if !dropped && !since.any(|written| overlap(*written, range)) {
                reads.no_overlap.add(bytes);
            }
        }
        *last = Last {
            repeated: true,
            ..now
        };
    }

    pub fn texture(&mut self, key: &TextureKey, bytes: u64, compared: Compared) {
        let again = self.seen.textures.contains(key);
        if !again && self.seen.textures.len() == MEASURED_PLACES {
            self.totals.dropped[0] += 1;
            return;
        }
        let before = self.before.textures.contains(key);
        self.seen.textures.insert(*key);
        let used = if again { 2 } else { usize::from(before) };
        self.totals.textures[used][compared as usize].add(bytes);
    }
}
