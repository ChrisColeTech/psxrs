//! The put-off label writes (`executor/deferred.rs`) before a wave-model dispatch
//! (docs/waves/WAIT-FL.md step 2). The wave model reads guest memory by address, so every
//! put-off write landed before it: each label's batch was waited for on the device, a draw
//! batch's end most of the time, whether the dispatch reads the label or not. As a lane
//! dispatch's labels are (`compute_lane_labels.rs`), they are now written by the queue
//! itself ahead of the dispatch, after their batches there, and stay put off for the guest:
//!
//! - one that reaches a range the dispatch may store to lands first, its batch waited for: the
//!   host's write of it later would undo the store;
//! - a dispatch that may store anywhere, or to an image, lands every one, as before;
//! - one the queue can't write (no proof, a clock) lands too: then every one does.

use os::GuestAccess;
use os::sections::GuestSections;

use crate::model::Error;
use crate::services::platform::WaveRunner;

/// How far past a planned store's ends a put-off write still counts as reaching it.
const NEAR: u64 = 256;

/// The guest's sections for the dispatch, the labels it may read on the queue ahead of it.
/// `planned`: the ranges it may store to (`None`: anywhere), and whether it stores an image.
pub(super) fn sections<'a>(
    guest: &'a dyn GuestAccess,
    planned: (Option<&[(u64, u64)]>, bool),
    runner: &mut WaveRunner,
) -> Result<Option<&'a dyn GuestSections>, Error> {
    let mut ahead = |address, word| runner.label_ahead(address, word);
    landed(guest, planned, &mut ahead)
}

/// As `sections`, with `ahead` writing one word on the queue (false: it can't).
pub(super) fn landed<'a>(
    guest: &'a dyn GuestAccess,
    (stores, images): (Option<&[(u64, u64)]>, bool),
    ahead: &mut dyn FnMut(u64, u32) -> Result<bool, Error>,
) -> Result<Option<&'a dyn GuestSections>, Error> {
    let Some(stores) = stores.filter(|_| !images) else {
        return Ok(guest.sections());
    };
    for &(address, bytes) in stores {
        let from = address.saturating_sub(NEAR);
        if guest
            .sections_for(from, bytes.saturating_add(2 * NEAR))
            .is_none()
        {
            return Ok(None);
        }
    }
    let mut failed = None;
    let mut queue = |address, word| match ahead(address, word) {
        Ok(queued) => queued,
        Err(error) => {
            failed = Some(error);
            false
        }
    };
    let queued = guest.queue_pending(0, u64::MAX, &mut queue);
    if let Some(error) = failed {
        return Err(error);
    }
    Ok(match queued {
        true => guest.sections_for(0, 0),
        false => guest.sections(),
    })
}

#[cfg(test)]
#[path = "tests/compute_wave_labels.rs"]
mod tests;
