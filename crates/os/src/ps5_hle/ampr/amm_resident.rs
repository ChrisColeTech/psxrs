//! Whether guest memory is a partially resident (PRT) range of the AMM: one the title mapped
//! with `MapAsPrt` and gave backing to page by page (`amm_pool.rs`). A page of it without
//! backing is a hole, which the console reads as zeros, where any other page that is not
//! committed faults. The GPU side asks this before it reads a surface that has holes.

use std::sync::{Arc, Mutex, Weak};

use super::amm_pool::Pool;

/// The pool of the AMM registered last (a process has one).
static LATEST: Mutex<Weak<Mutex<Pool>>> = Mutex::new(Weak::new());

/// Makes `pool` the one `partially_resident` answers for.
pub(super) fn publish(pool: &Arc<Mutex<Pool>>) {
    if let Ok(mut latest) = LATEST.lock() {
        *latest = Arc::downgrade(pool);
    }
}

/// Whether all of `[address, address + bytes)` is inside one partially resident range.
pub fn partially_resident(address: u64, bytes: u64) -> bool {
    match LATEST.lock() {
        Ok(latest) => resident_in(&latest, address, bytes),
        Err(_) => false,
    }
}

fn resident_in(pool: &Weak<Mutex<Pool>>, address: u64, bytes: u64) -> bool {
    let Some(pool) = pool.upgrade() else {
        return false;
    };
    pool.lock().is_ok_and(|pool| pool.is_prt(address, bytes))
}

#[cfg(test)]
#[path = "tests/amm_resident.rs"]
mod tests;
