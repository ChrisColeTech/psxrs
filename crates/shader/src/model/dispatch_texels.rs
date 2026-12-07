//! Where a texel store goes, and that no two threads store to the same texel.
//!
//! Each coordinate must be a constant, or a constant plus the thread's place on one axis of
//! the dispatch: its number in the group plus its group's number times the group's size.
//! All of one binding's accesses name the same mip level (`dispatch_levels.rs`).
//! No two coordinates follow the same axis, and every axis on which threads differ is
//! followed by one. Then two threads store to different texels. A texel outside the image is
//! skipped by the module, so the coordinates need no range; one that could wrap past 32 bits
//! is refused, because two places could then meet. A texel load of an image the module also
//! stores to is checked the same way (its refusals name it a store too), and must then be at
//! the stores' place (`dispatch_overlaps.rs`).

use super::dispatch_module::{Threads, refuse};
use super::thread_address::{ThreadAddress, ThreadAddresses};
use super::{Error, ValueId};

/// Each coordinate's address, `None` past the image's.
pub(super) type TexelPlace = [Option<ThreadAddress>; 3];

/// The dispatch axis a coordinate follows: `Ok(None)` for one that every thread has the same.
/// It follows an axis with a step of one or more texels: the step times the thread's number,
/// plus the step times the group's size times the group's number. Then two threads apart on
/// that axis are at least a step apart.
fn followed(address: ThreadAddress, threads: &Threads) -> Result<Option<usize>, ()> {
    let moving = |axis: usize| threads.counts[axis] > 1;
    let mut found = None;
    for (axis, &group_size) in threads.group.iter().enumerate() {
        let (own, group) = (axis, axis + 3);
        let uses = |part: usize| moving(part) && address.factors[part] != 0;
        if !uses(own) && !uses(group) {
            continue;
        }
        let step = match moving(own) {
            true => address.factors[own],
            false => address.factors[group] / group_size.max(1),
        };
        let own_right = !moving(own) || address.factors[own] == step;
        let whole_groups = step.checked_mul(group_size);
        let group_right = !moving(group) || whole_groups == Some(address.factors[group]);
        if found.is_some() || step == 0 || !own_right || !group_right {
            return Err(());
        }
        found = Some(axis);
    }
    Ok(found)
}

/// The mip level a texel store or load names (0 when it names none), relative to the T#'s
/// base level: it must be one number for the dispatch, and the device then binds the image
/// as a view of that level alone (`DispatchInputs::levels`; `backend/spirv/image_stores.rs`).
pub(super) fn constant_level(
    binding: u32,
    level: Option<ValueId>,
    addresses: &ThreadAddresses,
) -> Result<u32, Error> {
    let Some(level) = level else { return Ok(0) };
    match addresses.get(level) {
        Some(address) if address.factors.iter().all(|f| *f == 0) => Ok(address.base),
        _ => refuse(format!(
            "the mip level of an image access through binding {binding} isn't one number for \
             the dispatch"
        )),
    }
}

/// The place of a store through `binding` at `coordinates`, once it is shown that no two
/// threads' places are the same, except through a coordinate that is a sum shifted right
/// (`ThreadAddresses::floor_of`): the second value is each coordinate's shift. Threads then
/// store to one texel, a **joint** store (`StorePlace::Joint`): which thread's value stays is
/// the order of the writes, which the console leaves open too, so any one is an outcome the
/// console can have (an assumption: no measurement). A joint binding's texels are never loaded
/// by the module (`dispatch_overlaps.rs`), so no thread reads what another wrote.
pub(super) fn texel_place(
    binding: u32,
    coordinates: [Option<ValueId>; 3],
    addresses: &ThreadAddresses,
    threads: &Threads,
) -> Result<(TexelPlace, [u32; 3]), Error> {
    let mut place = [None; 3];
    let mut shifts = [0_u32; 3];
    let mut followers = [0_u32; 3];
    for (index, coordinate) in coordinates.into_iter().enumerate() {
        let Some(id) = coordinate else { continue };
        let Some(address) = addresses.get(id).or_else(|| {
            let (sum, shift) = addresses.floor_of(id).filter(|(_, shift)| *shift > 0)?;
            shifts[index] = shift;
            Some(sum)
        }) else {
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
    Ok((place, shifts))
}
