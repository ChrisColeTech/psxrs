use std::cell::Cell;

use ash::vk::{self, Handle};

use super::{Pair, TimestampPools};
use crate::constants::timestamps::PAIRS as TIMESTAMP_PAIRS;
use crate::model::Error;

/// Claims a pair; each pool made is numbered from 1 and has its size written to `sizes`.
fn claim(pools: &TimestampPools, made: &Cell<u64>, sizes: &Cell<u32>) -> Pair {
    let make = |queries| {
        made.set(made.get() + 1);
        sizes.set(queries);
        Ok(vk::QueryPool::from_raw(made.get()))
    };
    pools.claim(make).expect("a pair")
}

/// As many `Commands` as a pool has pairs share one pool, each with two queries of its own;
/// the next one makes a second pool. On macOS that is 64 to a pool (FAULT-FL: a pool each
/// went past the device's counter sample buffers); elsewhere 1, a pool each as before.
#[test]
fn a_pool_serves_as_many_claims_as_it_has_pairs() {
    let (pools, made, sizes) = (TimestampPools::default(), Cell::new(0), Cell::new(0));
    let pairs: Vec<Pair> = (0..TIMESTAMP_PAIRS)
        .map(|_| claim(&pools, &made, &sizes))
        .collect();
    assert_eq!((made.get(), pools.pools()), (1, 1));
    assert_eq!(sizes.get(), 2 * TIMESTAMP_PAIRS);
    for (at, pair) in pairs.iter().enumerate() {
        assert_eq!(pair.pool.as_raw(), 1);
        assert_eq!(pair.first, 2 * at as u32, "no two claims share a query");
    }
    let next = claim(&pools, &made, &sizes);
    assert_eq!((next.pool.as_raw(), next.first), (2, 0));
    assert_eq!((made.get(), pools.pools()), (2, 2));
}

/// First Light's count: 100 `Commands` at once need two pools on macOS, not 100.
#[cfg(target_os = "macos")]
#[test]
fn a_hundred_claims_make_two_pools_on_macos() {
    let (pools, made, sizes) = (TimestampPools::default(), Cell::new(0), Cell::new(0));
    for _ in 0..100 {
        claim(&pools, &made, &sizes);
    }
    assert_eq!((made.get(), pools.pools()), (2, 2));
}

/// A pair given back is the next one claimed; a pool is handed out for destruction when its
/// last pair comes back, and only then.
#[test]
fn a_released_pair_is_reused_and_an_empty_pool_is_handed_back() {
    let (pools, made, sizes) = (TimestampPools::default(), Cell::new(0), Cell::new(0));
    let first = claim(&pools, &made, &sizes);
    let others: Vec<Pair> = (1..TIMESTAMP_PAIRS)
        .map(|_| claim(&pools, &made, &sizes))
        .collect();
    let second = claim(&pools, &made, &sizes);
    assert_eq!(second.pool.as_raw(), 2);
    if let Some(other) = others.first() {
        assert_eq!(pools.release(*other), None, "its pool has pairs in use");
        assert_eq!(claim(&pools, &made, &sizes), *other);
    }
    assert_eq!(pools.release(second), Some(second.pool));
    assert_eq!(pools.pools(), 1);
    for other in &others {
        assert_eq!(pools.release(*other), None);
    }
    assert_eq!(pools.release(first), Some(first.pool));
    assert_eq!(pools.pools(), 0);
    assert_eq!(pools.release(first), None, "a pool that is gone");
    assert_eq!(made.get(), 2);
}

/// A pool that can't be made is the claim's error, and nothing is kept for it.
#[test]
fn a_failed_pool_is_the_claims_error() {
    let pools = TimestampPools::default();
    let refused = pools.claim(|_| Err(Error::Driver("no pool".into())));
    assert!(refused.is_err());
    assert_eq!(pools.pools(), 0);
}
