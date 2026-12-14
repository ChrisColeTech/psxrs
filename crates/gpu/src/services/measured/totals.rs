//! What submits read and did, added up.

use std::collections::BTreeSet;
use std::time::Duration;

use super::dispatch_cost::Group;
use super::kinds::{KINDS, POINTS, SPANS};
use crate::constants::MEASURED_PROGRAMS;

/// How many reads there were, and their bytes.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(super) struct Amount(pub u64, pub u64);

impl Amount {
    pub fn add(&mut self, bytes: u64) {
        self.more(Self(1, bytes));
    }

    pub fn more(&mut self, other: Self) {
        self.0 += other.0;
        self.1 += other.1;
    }
}

/// One kind of read. A place is an exact range, and "again" is a read of it after its first
/// in the same submit.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(super) struct Reads {
    pub all: Amount,
    pub time: Duration,
    /// Each submit's places, and those of them that it read more than once.
    pub places: u64,
    pub repeated: u64,
    /// First reads in a submit of places that the submit before it also read, and the ones
    /// with a flip between the two submits' starts.
    pub before: Amount,
    pub before_flip: Amount,
    /// New places that overlap another place of the submit. Only textures are checked.
    pub overlapping: Amount,
    pub again: Amount,
    /// The ones with no fence, wait or executor write since the place's last read.
    pub no_write: Amount,
    /// The ones with no fence, wait or **overlapping** executor write since then.
    pub no_overlap: Amount,
    /// The ones with a point of each kind since then. One read can be in several.
    pub between: [Amount; POINTS.len()],
    /// Reads of a place that the same draw read before, and their time.
    pub same_draw: Amount,
    pub same_draw_time: Duration,
}

impl Reads {
    pub fn more(&mut self, other: &Self) {
        self.time += other.time;
        self.places += other.places;
        self.repeated += other.repeated;
        self.all.more(other.all);
        self.before.more(other.before);
        self.before_flip.more(other.before_flip);
        self.overlapping.more(other.overlapping);
        self.again.more(other.again);
        self.no_write.more(other.no_write);
        self.no_overlap.more(other.no_overlap);
        self.same_draw.more(other.same_draw);
        self.same_draw_time += other.same_draw_time;
        for (mine, theirs) in self.between.iter_mut().zip(other.between) {
            mine.more(theirs);
        }
    }
}

#[derive(Debug, Default)]
pub(super) struct Totals {
    pub dispatch: Option<Box<Group>>,
    pub submits: u64,
    /// The submits' time, from when they have the renderer. It is exactly the sum of the
    /// timers' own times, the phases' and the next two.
    pub submitting: Duration,
    /// The time outside every timer.
    pub rest: Duration,
    /// What tracking the reads, writes and uses cost.
    pub cost: Duration,
    /// The phases inside the submits, without that cost.
    pub phases: Duration,
    pub spans: [(u64, Duration); SPANS.len()],
    pub reads: [Reads; KINDS.len()],
    pub points: [u64; POINTS.len()],
    /// Uses of textures, by `Compared`: the first in a submit when the submit before didn't use
    /// the texture, the first when it did (so "same" is unchanged since then), and later ones.
    pub textures: [[Amount; 3]; 3],
    pub programs: BTreeSet<u64>,
    /// What didn't fit: places and textures, writes, programs.
    pub dropped: [u64; 3],
}

impl Totals {
    pub fn add(&mut self, other: &Self) {
        if let Some(group) = &other.dispatch {
            self.dispatch.get_or_insert_with(Box::default).merge(group);
        }
        self.submits += other.submits;
        self.submitting += other.submitting;
        self.rest += other.rest;
        self.cost += other.cost;
        self.phases += other.phases;
        for (mine, theirs) in self.spans.iter_mut().zip(other.spans) {
            mine.0 += theirs.0;
            mine.1 += theirs.1;
        }
        for (mine, theirs) in self.reads.iter_mut().zip(&other.reads) {
            mine.more(theirs);
        }
        let uses = self.textures.iter_mut().flatten();
        for (mine, theirs) in uses.zip(other.textures.into_iter().flatten()) {
            mine.more(theirs);
        }
        let points = self.points.iter_mut().zip(other.points);
        let dropped = self.dropped.iter_mut().zip(other.dropped);
        for (mine, theirs) in points.chain(dropped) {
            *mine += theirs;
        }
        for hash in &other.programs {
            self.pixel_program(*hash);
        }
    }

    pub fn pixel_program(&mut self, hash: u64) {
        if self.programs.len() < MEASURED_PROGRAMS || self.programs.contains(&hash) {
            self.programs.insert(hash);
        } else {
            self.dropped[2] += 1;
        }
    }
}
