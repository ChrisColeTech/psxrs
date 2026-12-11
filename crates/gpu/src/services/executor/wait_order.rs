//! A `WAIT_REG_MEM` on memory met in queue order (docs/waves/M7.md §28.4): the command processor
//! tests the word as the packets before it leave it, its own end-of-pipe and end-of-shader labels
//! included, which it writes in order; it doesn't wait for the draws before it to finish. When
//! that word meets the wait, nothing is finished or waited for here: the device runs the work
//! after it after the work before it, as one queue does. Otherwise the wait finishes the draws,
//! lands the writes put off and polls memory, as before (`memory::wait`).
//! reference-matched: shadPS4 `video_core/amdgpu/liverpool.cpp:728-759` (EOS and EOP labels
//! written as the packet is processed), `:848-864` (the wait tests memory and yields; it never
//! waits for the rasterizer).

use std::sync::atomic::{AtomicU64, Ordering};

use super::deferred::InOrder;
use super::{Ordered, memory};
use crate::model::Error;

/// Waits met in queue order, and waits that finished the draws before them.
static MET: AtomicU64 = AtomicU64::new(0);
static FINISHED: AtomicU64 = AtomicU64::new(0);

/// Whether the wait in `body` is met by its memory word as the packets before it leave it: the
/// writes put off (`Ordered`), or those the device makes after the dispatches put off
/// (`queued`, `Renderer::queued_word`); a word both write is left to the old path.
pub(super) fn met_in_order(
    body: &[u32],
    memory: &Ordered<'_>,
    queued: impl FnOnce(u64) -> Option<Option<u32>>,
) -> Result<bool, Error> {
    let Ok([control, low, high, reference, mask]) = memory::words(body) else {
        return Ok(false);
    };
    if control & 1 << 4 == 0 {
        return Ok(false);
    }
    let address = u64::from(low & !3) | u64::from(high) << 32;
    let value = match (memory.in_order(address)?, queued(address)) {
        (InOrder::Value(value), None) | (InOrder::Memory, Some(Some(value))) => value,
        (InOrder::Unknown, _) | (_, Some(_)) => return Ok(count(false, &UNREAD)),
        (InOrder::Memory, None) => {
            let mut bytes = [0u8; 4];
            if memory.memory.read(address, &mut bytes).is_err() {
                return Ok(count(false, &UNREAD));
            }
            u32::from_le_bytes(bytes)
        }
    };
    let met = memory::compare(control, value & mask, reference).unwrap_or(false);
    Ok(count(met, &NOT_YET))
}

/// Of the finished: a word a put-off write or a queued copy covers that can't be read in
/// order, and a word that doesn't meet the wait yet.
static UNREAD: AtomicU64 = AtomicU64::new(0);
static NOT_YET: AtomicU64 = AtomicU64::new(0);

fn count(met: bool, why: &AtomicU64) -> bool {
    let counter = if met { &MET } else { &FINISHED };
    counter.fetch_add(1, Ordering::Relaxed);
    if !met {
        why.fetch_add(1, Ordering::Relaxed);
    }
    met
}

/// `lift progress memory waits: ...`, since the last one.
pub fn wait_line() -> String {
    let [met, finished, unread, not_yet] =
        [&MET, &FINISHED, &UNREAD, &NOT_YET].map(|it| it.swap(0, Ordering::Relaxed));
    match met + finished {
        0 => String::new(),
        _ => format!(
            "lift progress memory waits: {met} met in queue order, {finished} finished the draws \
             before them ({unread} not readable in order, {not_yet} not met yet)\n"
        ),
    }
}

#[cfg(test)]
#[path = "tests/wait_order.rs"]
mod tests;
