//! Which OS thread of the guest process is which guest thread. The runner keeps one TLS slot
//! for this (`context_slot`, `lift/runner_c.rs`): every guest thread's value there points at
//! its `ThreadContext`, its guest id and then its `Cpu`. The same lookup serves
//! `PSXRS_LIFT_WHERE` and the fault report. The slot's index isn't visible from outside, so it is
//! found as the one slot where a thread holds guest id 1 and every value that is set reads as a
//! distinct guest id with a `Cpu`. A test keeps the runner's side of this in step.

use std::collections::HashMap;

use crate::constants::sample as words;

/// One OS thread and its TLS slot values.
pub(crate) struct Slots {
    pub os_id: u32,
    pub values: Vec<u64>,
}

/// The guest id each OS thread runs, by reading `ThreadContext`s with `read` (its id and `Cpu`
/// pointer, or `None` if it can't be read). An error when no slot, or more than one, fits.
pub(crate) fn guest_ids(
    threads: &[Slots],
    read: impl Fn(u64) -> Option<(u64, u64)>,
) -> Result<HashMap<u64, u32>, String> {
    let slots = threads
        .iter()
        .map(|thread| thread.values.len())
        .max()
        .unwrap_or(0);
    let mut found = Vec::new();
    for slot in 0..slots {
        if let Some(ids) = fits(threads, slot, &read) {
            found.push((slot, ids));
        }
    }
    match found.len() {
        1 => Ok(found.swap_remove(0).1),
        0 => Err("no TLS slot holds guest thread 1's context yet".to_owned()),
        _ => {
            let slots: Vec<String> = found.iter().map(|(slot, _)| slot.to_string()).collect();
            Err(format!(
                "TLS slots {} all look like the guest's context",
                slots.join(", ")
            ))
        }
    }
}

fn fits(
    threads: &[Slots],
    slot: usize,
    read: &impl Fn(u64) -> Option<(u64, u64)>,
) -> Option<HashMap<u64, u32>> {
    let mut ids = HashMap::new();
    for thread in threads {
        let value = thread.values.get(slot).copied().unwrap_or(0);
        if value == 0 {
            continue;
        }
        let (id, cpu) = read(value)?;
        if id == 0 || id >= words::GUEST_THREADS || cpu == 0 {
            return None;
        }
        if ids.insert(id, thread.os_id).is_some() {
            return None;
        }
    }
    ids.contains_key(&1).then_some(ids)
}
