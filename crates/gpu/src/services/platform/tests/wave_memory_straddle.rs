//! The lookup cache may be the last owner of a buffer already named by a command.
use super::{ALIGN, BTreeMap, LANE_STRADDLES, install};
use crate::services::platform::host_spans::IMPORT_CHUNK;
use std::sync::Arc;

#[test]
fn wider_crossing_at_the_same_low_keeps_the_recorded_buffer() {
    let low = IMPORT_CHUNK - ALIGN;
    let mut cache = BTreeMap::new();
    let mut pending = Vec::new();
    install(&mut cache, low, Arc::new(2 * ALIGN), |old| {
        pending.push(old)
    });
    let recorded = Arc::downgrade(&cache[&low]);
    assert!(pending.is_empty());
    // The second binding crosses the same grid boundary but ends one page later.
    install(&mut cache, low, Arc::new(3 * ALIGN), |old| {
        pending.push(old)
    });
    assert_eq!(*cache[&low], 3 * ALIGN);
    assert_eq!(recorded.upgrade().as_deref(), Some(&(2 * ALIGN)));
    pending.clear();
    assert!(recorded.upgrade().is_none());
}

#[test]
fn full_cache_turnover_keeps_every_displaced_import_until_retirement() {
    let mut cache = BTreeMap::new();
    let mut pending = Vec::new();
    for i in 1..=LANE_STRADDLES {
        let low = i as u64 * IMPORT_CHUNK - ALIGN;
        install(&mut cache, low, Arc::new(i), |old| pending.push(old));
    }
    assert!(pending.is_empty());
    let recorded: Vec<_> = cache.values().map(Arc::downgrade).collect();
    let next = (LANE_STRADDLES as u64 + 1) * IMPORT_CHUNK - ALIGN;
    install(&mut cache, next, Arc::new(0), |old| pending.push(old));
    assert_eq!(cache.len(), 1);
    assert!(recorded.iter().all(|old| old.upgrade().is_some()));
    pending.clear();
    assert!(recorded.iter().all(|old| old.upgrade().is_none()));
    assert_eq!(*cache[&next], 0);
}
