//! The device's timestamp query pools, from which each `Commands` claims the two queries its
//! `Timestamps` write. A pool holds `PAIRS` pairs (`constants/timestamps.rs`), a pair goes
//! back when its `Commands` is dropped, and a pool none of whose pairs is in use is destroyed.
//!
//! Why they are shared (docs/waves/FAULT-FL.md, fault 3): MoltenVK backs every timestamp pool
//! with one `MTLCounterSampleBuffer`, and the device makes only so many of them. With a pool
//! per `Commands`, First Light's on-demand ones (wave runs, upload and unwaited batches,
//! flight slots) went past that; each further pool logged `VK_ERROR_OUT_OF_DEVICE_MEMORY` and
//! was given CPU-side times in place of the device's. With one pair a pool (every host but
//! macOS) the calls are the ones made before: a pool of two queries per `Commands`.
//!
//! Vulkan 1.3, "Queries": a query pool is externally synchronized only for its destruction;
//! recording a reset or a write of some of its queries into one command buffer, and reading
//! their results, may run beside another thread's use of its other queries.

use std::sync::{Mutex, PoisonError};

use ash::vk;

use crate::constants::timestamps::PAIRS;
use crate::model::Error;

/// Two queries of a pool: `first` and the one after it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Pair {
    pub pool: vk::QueryPool,
    pub first: u32,
}

struct Shared {
    pool: vk::QueryPool,
    /// Which of its pairs are claimed.
    used: Vec<bool>,
}

#[derive(Default)]
pub(crate) struct TimestampPools {
    pools: Mutex<Vec<Shared>>,
}

impl TimestampPools {
    /// A pair nobody has. `make` makes a pool of that many queries when every pool is full.
    pub fn claim(
        &self,
        make: impl FnOnce(u32) -> Result<vk::QueryPool, Error>,
    ) -> Result<Pair, Error> {
        let mut pools = self.pools.lock().unwrap_or_else(PoisonError::into_inner);
        for shared in pools.iter_mut() {
            let pool = shared.pool;
            let free = shared.used.iter_mut().enumerate().find(|(_, used)| !**used);
            if let Some((at, used)) = free {
                *used = true;
                let first = 2 * at as u32;
                return Ok(Pair { pool, first });
            }
        }
        let pool = make(2 * PAIRS)?;
        let mut used = vec![false; PAIRS as usize];
        if let Some(first) = used.first_mut() {
            *first = true;
        }
        pools.push(Shared { pool, used });
        Ok(Pair { pool, first: 0 })
    }

    /// Gives a pair back. Answers its pool when no pair of it is claimed any more: the pool is
    /// out of this list, and the caller destroys it.
    pub fn release(&self, pair: Pair) -> Option<vk::QueryPool> {
        let mut pools = self.pools.lock().unwrap_or_else(PoisonError::into_inner);
        let at = pools.iter().position(|shared| shared.pool == pair.pool)?;
        let shared = pools.get_mut(at)?;
        if let Some(used) = shared.used.get_mut((pair.first / 2) as usize) {
            *used = false;
        }
        if shared.used.iter().any(|used| *used) {
            return None;
        }
        Some(pools.swap_remove(at).pool)
    }

    /// How many pools there are.
    #[cfg(test)]
    pub fn pools(&self) -> usize {
        self.pools
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .len()
    }
}

#[cfg(test)]
#[path = "tests/timestamp_pools.rs"]
mod tests;
