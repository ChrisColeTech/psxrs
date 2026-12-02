//! The reads that one draw makes of exactly a range it has read already (BATCH.md, W-BATCH
//! CPU (a)): what answering them from the draw's first read would save. Only counted.

use std::cell::RefCell;
use std::collections::HashSet;
use std::time::Duration;

use super::kinds::Place;
use super::open::Open;

thread_local! {
    static READ: RefCell<HashSet<Place>> = RefCell::new(HashSet::new());
}

/// A draw starts reading: nothing is read by it yet.
pub(crate) fn draw_begins() {
    super::tracked(|_| begin());
}

fn begin() {
    READ.with_borrow_mut(HashSet::clear);
}

/// Whether the draw has read exactly this place before; it has now.
fn again(place: Place) -> bool {
    READ.with_borrow_mut(|read| !read.insert(place))
}

/// Counts the read, which took `took`, when its draw has read its place before.
pub(super) fn note(open: &mut Open, place: Place, took: Duration) {
    if again(place) {
        let reads = &mut open.totals.reads[place.0 as usize];
        reads.same_draw.add(place.2);
        reads.same_draw_time += took;
    }
}

#[cfg(test)]
#[path = "tests/same_draw.rs"]
mod tests;
