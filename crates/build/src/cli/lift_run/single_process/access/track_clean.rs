//! The ranges the write tracker (`track.rs`) last found clean: every page armed and none
//! reported written by that look. Each is kept with the count of writes then (the guard's
//! disarming faults, and the tracker's device writes, imports and layout changes) and the
//! latest report that found any of its pages written. While that count stands, no page
//! anywhere was disarmed and none was reported written, so a look at the same range finds
//! what the walk over its pages would, without walking them: a texture of megabytes that
//! hundreds of draws a frame look at is hundreds of pages each time.

use std::collections::HashMap;

use crate::constants::track::CLEAN_RANGES;

/// Writes by the CPU, and by anything else.
pub(super) type Writes = (u64, u64);

#[derive(Default)]
pub(super) struct Clean {
    /// By address and length: the writes when it was found clean, and its latest report.
    ranges: HashMap<(u64, u64), (Writes, u64)>,
}

impl Clean {
    /// The latest report that found a page of `range` written, when the range was found
    /// clean and nothing was written since: `now` is the count then.
    pub fn get(&self, range: (u64, u64), now: Writes) -> Option<u64> {
        let (then, latest) = self.ranges.get(&range)?;
        (*then == now).then_some(*latest)
    }

    /// A walk found `range` clean, with the writes `then` counted before it began.
    pub fn put(&mut self, range: (u64, u64), then: Writes, latest: u64) {
        if self.ranges.len() >= CLEAN_RANGES {
            self.ranges.clear();
        }
        self.ranges.insert(range, (then, latest));
    }
}
