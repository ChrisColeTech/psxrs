//! The put-off label writes (`executor/deferred.rs`) that reach a lane dispatch's ranges
//! (docs/waves/FPS2-FL.md steps 2 and 3). The device reads those bytes when the dispatch
//! runs, after the labels' batches in the queue, so the words must be there by then:
//!
//! - one that reaches a range the dispatch only reads is written by the queue itself, ahead
//!   of the dispatch (`WaveRunner::label_ahead`), and stays put off for the guest: nothing is
//!   waited for but the recording thread's send of its batch;
//! - one that reaches a range the dispatch stores to lands first, its batch waited for: the
//!   host's write of it later would undo the store.
//!
//! The others stay put off.

use os::GuestAccess;

use crate::model::Error;
use crate::services::platform::{LaneRange, WaveRunner};

/// How far past a range's ends a put-off write still counts as reaching it: a binding starts
/// before its range and is padded past it by less.
const NEAR: u64 = 256;

/// `stores_known`: the dispatch stores only to its stored ranges (`lane_stores`); one that may
/// store anywhere lands every write that reaches a range.
pub(crate) fn land_reached(
    (ranges, stores_known): (&[LaneRange], bool),
    guest: &dyn GuestAccess,
    runner: &mut WaveRunner,
) -> Result<(), Error> {
    for range in ranges {
        let bytes = range.padded.unwrap_or(0).max(range.bytes);
        let (from, reach) = (range.address.saturating_sub(NEAR), bytes + 2 * NEAR);
        let mut failed = None;
        let mut queue = |address, word| match runner.label_ahead(address, word) {
            Ok(queued) => queued,
            Err(error) => {
                failed = Some(error);
                false
            }
        };
        let queued = stores_known
            && !reaches_a_store(ranges, (from, reach))
            && guest.queue_pending(from, reach, &mut queue);
        if let Some(error) = failed {
            return Err(error);
        }
        if !queued && guest.sections_for(from, reach).is_none() {
            let text = format!("a put-off write near {:#x} did not land", range.address);
            return Err(Error::Guest(text));
        }
    }
    Ok(())
}

/// Whether the dispatch stores anywhere in the reach: by this range or one that overlaps it.
fn reaches_a_store(ranges: &[LaneRange], (from, reach): (u64, u64)) -> bool {
    let stores = |it: &&LaneRange| it.stored;
    ranges.iter().filter(stores).any(|it| {
        let bytes = it.padded.unwrap_or(0).max(it.bytes);
        let (start, end) = (it.address.saturating_sub(NEAR), it.address + bytes + NEAR);
        from < end && start < from.saturating_add(reach)
    })
}
