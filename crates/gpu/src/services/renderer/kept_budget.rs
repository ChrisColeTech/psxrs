//! How many bytes of new textures kept tables read now (lead, 2026-12-06: no frame over a few
//! hundred ms). GTA VI's T# table brings 13,000 new textures (4.6 GB) at its first use, which
//! took 18 s in one frame (o12) and trips the game's own 30 s watchdog when longer (o11). A
//! use reads new textures while the budget lasts; the rest are `TableEntry::Pending`, the null
//! image, and later uses read them as the budget refills (`kept_tables.rs`): the textures come
//! in over seconds while the game keeps flipping, as streamed textures do.
//!
//! The budget is a bucket of bytes that fills at `TABLE_TEXTURE_BYTES_PER_SECOND` up to
//! `TABLE_TEXTURE_BURST_BYTES`. A read may start whenever the bucket isn't empty, so one texture
//! larger than the burst still comes, and takes the bucket below zero for a while.

use std::sync::{Mutex, PoisonError};
use std::time::Instant;

use crate::constants::{TABLE_TEXTURE_BURST_BYTES, TABLE_TEXTURE_BYTES_PER_SECOND};

#[derive(Debug)]
struct Bucket {
    /// Bytes that may be read; below zero after a read larger than what was left.
    bytes: i64,
    filled: Option<Instant>,
}

#[derive(Debug)]
pub(crate) struct Budget {
    bucket: Mutex<Bucket>,
    /// Bytes a second, and the most the bucket holds.
    rate: (u64, u64),
}

impl Default for Budget {
    fn default() -> Self {
        Self::new(TABLE_TEXTURE_BYTES_PER_SECOND, TABLE_TEXTURE_BURST_BYTES)
    }
}

impl Budget {
    pub fn new(per_second: u64, burst: u64) -> Self {
        let bucket = Bucket {
            bytes: i64::try_from(burst).unwrap_or(i64::MAX),
            filled: None,
        };
        Self {
            bucket: Mutex::new(bucket),
            rate: (per_second, burst),
        }
    }

    /// Whether a new texture may be read now.
    pub fn may_read(&self) -> bool {
        self.may_read_at(Instant::now())
    }

    fn may_read_at(&self, now: Instant) -> bool {
        let mut bucket = self.bucket.lock().unwrap_or_else(PoisonError::into_inner);
        let (per_second, burst) = self.rate;
        if let Some(filled) = bucket.filled {
            let seconds = now.saturating_duration_since(filled).as_secs_f64();
            let added = (seconds * per_second as f64) as i64;
            bucket.bytes = (bucket.bytes + added).min(i64::try_from(burst).unwrap_or(i64::MAX));
        }
        bucket.filled = Some(now);
        bucket.bytes > 0
    }

    /// A new texture of `bytes` was read.
    pub fn spent(&self, bytes: u64) {
        let mut bucket = self.bucket.lock().unwrap_or_else(PoisonError::into_inner);
        bucket.bytes -= i64::try_from(bytes).unwrap_or(i64::MAX);
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    #[test]
    fn a_burst_then_the_rate() {
        let budget = Budget::new(1000, 100);
        let start = Instant::now();
        assert!(budget.may_read_at(start));
        budget.spent(150);
        assert!(!budget.may_read_at(start), "50 below zero");
        assert!(
            !budget.may_read_at(start + Duration::from_millis(50)),
            "back to 0"
        );
        assert!(
            budget.may_read_at(start + Duration::from_millis(60)),
            "10 bytes"
        );
        assert!(budget.may_read_at(start + Duration::from_secs(10)), "full");
        budget.spent(100);
        assert!(
            !budget.may_read_at(start + Duration::from_secs(10)),
            "a full burst at most"
        );
    }
}
