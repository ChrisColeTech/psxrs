//! Where a texel store goes, and that no two threads store to the same texel.
//!
//! Each coordinate must be a constant, or a constant plus the thread's place on one axis of
//! the dispatch: its number in the group plus its group's number times the group's size.
//! No two coordinates follow the same axis, and every axis on which threads differ is
//! followed by one. Then two threads store to different texels. A texel outside the image is
//! skipped by the module, so the coordinates need no range; one that could wrap past 32 bits
//! is refused, because two places could then meet.

use super::dispatch_module::{Threads, refuse};
use super::thread_address::{ThreadAddress, ThreadAddresses};
use super::{Error, ValueId};

/// Each coordinate's address, `None` past the image's.
pub(super) type TexelPlace = [Option<ThreadAddress>; 3];

/// The dispatch axis a coordinate follows: `Ok(None)` for one that every thread has the same.
fn followed(address: ThreadAddress, threads: &Threads) -> Result<Option<usize>, ()> {
    let moving = |axis: usize| threads.counts[axis] > 1;
    let mut found = None;
    for (axis, &group_size) in threads.group.iter().enumerate() {
        let (own, group) = (axis, axis + 3);
        let uses = |part: usize| moving(part) && address.factors[part] != 0;
        if !uses(own) && !uses(group) {
            continue;
        }
        let own_right = !moving(own) || address.factors[own] == 1;
        let group_right = !moving(group) || address.factors[group] == group_size;
        if found.is_some() || !own_right || !group_right {
            return Err(());
        }
        found = Some(axis);
    }
    Ok(found)
}

/// The place of a store through `binding` at `coordinates`, once it is shown that no two
/// threads' places are the same.
pub(super) fn texel_place(
    binding: u32,
    coordinates: [Option<ValueId>; 3],
    addresses: &ThreadAddresses,
    threads: &Threads,
) -> Result<TexelPlace, Error> {
    let mut place = [None; 3];
    let mut followers = [0_u32; 3];
    for (index, coordinate) in coordinates.into_iter().enumerate() {
        let Some(id) = coordinate else { continue };
        let Some(address) = addresses.get(id) else {
            return refuse(format!(
                "coordinate {index} of an image store through binding {binding} needs more than \
                 the dispatch's words and the thread's numbers"
            ));
        };
        if threads.last(address).is_none() {
            return refuse(format!(
                "coordinate {index} of an image store through binding {binding} may wrap"
            ));
        }
        match followed(address, threads) {
            Ok(Some(axis)) => followers[axis] += 1,
            Ok(None) => {}
            Err(()) => {
                return refuse(format!(
                    "coordinate {index} of an image store through binding {binding} isn't one \
                     axis of the thread's place"
                ));
            }
        }
        place[index] = Some(address);
    }
    for (axis, followed) in followers.into_iter().enumerate() {
        let moving = threads.counts[axis] > 1 || threads.counts[axis + 3] > 1;
        if followed > 1 || (moving && followed == 0) {
            return refuse(format!(
                "two threads may store to the same texel through binding {binding} (axis \
                 {axis})"
            ));
        }
    }
    Ok(place)
}
