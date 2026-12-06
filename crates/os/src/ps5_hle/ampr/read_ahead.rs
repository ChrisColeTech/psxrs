//! Read-ahead for the read lanes (G50 (b)): a lane reads whole aligned `BLOCK`s of a file, a
//! run of missing ones in one host read, and keeps them (`KEPT_BYTES` at most, the least
//! recently used going first), so a later read of the same neighbourhood, or the next one
//! of a sequential stream, needs no trip to the disk. On a hard disk a read of 256 KiB costs
//! about one seek, as one of 4 KiB does. The title's files are only read (/app0), so a kept
//! block never goes stale. What a read gives is exactly what the file holds: a block past
//! the file's end is short, and the read stops there.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

use crate::FileSource;

pub(super) const BLOCK: u64 = 256 << 10;
const KEPT_BYTES: u64 = 256 << 20;

/// A kept block, by file id and block index: its bytes and when it was last used.
type Kept = HashMap<(u32, u64), (Arc<[u8]>, u64)>;

#[derive(Default)]
pub(super) struct Blocks {
    kept: Kept,
    bytes: u64,
    clock: u64,
}

impl Blocks {
    fn get(&mut self, key: (u32, u64)) -> Option<Arc<[u8]>> {
        self.clock += 1;
        let clock = self.clock;
        self.kept.get_mut(&key).map(|(block, used)| {
            *used = clock;
            Arc::clone(block)
        })
    }

    fn put(&mut self, key: (u32, u64), block: Arc<[u8]>) {
        self.clock += 1;
        self.bytes += block.len() as u64;
        if let Some((old, _)) = self.kept.insert(key, (block, self.clock)) {
            self.bytes -= old.len() as u64;
        }
        while self.bytes > KEPT_BYTES {
            let oldest = self.kept.iter().min_by_key(|(_, (_, used))| *used);
            let Some(oldest) = oldest.map(|(key, _)| *key) else {
                break;
            };
            if let Some((block, _)) = self.kept.remove(&oldest) {
                self.bytes -= block.len() as u64;
            }
        }
    }
}

/// Fills `out` from `offset` of file `id` through the kept blocks: the bytes given, short only
/// at the file's end (0 when a host read failed, as `reads.rs` takes it).
pub(super) fn read(
    blocks: &Mutex<Blocks>,
    (id, file): (u32, &mut dyn FileSource),
    offset: u64,
    out: &mut [u8],
) -> usize {
    if out.is_empty() {
        return 0;
    }
    let (first, last) = (offset / BLOCK, (offset + out.len() as u64 - 1) / BLOCK);
    let mut found: Vec<Option<Arc<[u8]>>> = {
        let mut kept = blocks.lock().unwrap_or_else(PoisonError::into_inner);
        (first..=last).map(|index| kept.get((id, index))).collect()
    };
    let mut index = 0;
    while index < found.len() {
        if found[index].is_some() {
            index += 1;
            continue;
        }
        let end = (index..found.len())
            .find(|&at| found[at].is_some())
            .unwrap_or(found.len());
        let mut span = vec![0u8; ((end - index) as u64 * BLOCK) as usize];
        let Ok(got) = file.read_at((first + index as u64) * BLOCK, &mut span) else {
            return 0;
        };
        let mut kept = blocks.lock().unwrap_or_else(PoisonError::into_inner);
        for (at, part) in (index..end).zip(span[..got].chunks(BLOCK as usize)) {
            let block: Arc<[u8]> = Arc::from(part);
            kept.put((id, first + at as u64), Arc::clone(&block));
            found[at] = Some(block);
        }
        if got < span.len() {
            // The file ends in this span: nothing past it is kept or given.
            found.truncate(index + got.div_ceil(BLOCK as usize));
            break;
        }
        index = end;
    }
    let mut done = 0;
    for (at, block) in found.iter().enumerate() {
        let Some(block) = block else { break };
        let start = if at == 0 {
            (offset % BLOCK) as usize
        } else {
            0
        };
        if start >= block.len() {
            break;
        }
        let take = (block.len() - start).min(out.len() - done);
        out[done..done + take].copy_from_slice(&block[start..start + take]);
        done += take;
        if block.len() < BLOCK as usize || done == out.len() {
            break;
        }
    }
    done
}

#[cfg(test)]
#[path = "tests/read_ahead.rs"]
mod tests;
