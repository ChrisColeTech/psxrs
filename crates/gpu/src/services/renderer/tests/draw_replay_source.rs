#![allow(clippy::expect_used)]

use super::super::super::{Error, GuestAccess, RegistryError, Sources};
use super::*;
use os::watch::{Stamp, Watched};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

#[derive(Default)]
struct Memory {
    reads: AtomicUsize,
    looks: AtomicUsize,
    byte: u8,
    fail: usize,
}

impl GuestAccess for Memory {
    fn read(&self, _: u64, into: &mut [u8]) -> Result<(), RegistryError> {
        if self.reads.fetch_add(1, Ordering::Relaxed) + 1 == self.fail {
            return Err(RegistryError::new("fixture", "read", "failed"));
        }
        into.fill(self.byte);
        Ok(())
    }

    fn write(&self, _: u64, _: &[u8]) -> Result<(), RegistryError> {
        unreachable!("read only")
    }

    fn watch(&self, _: u64, _: u64, _: Option<Stamp>) -> Watched {
        self.looks.fetch_add(1, Ordering::Relaxed);
        Watched {
            stamp: None,
            unchanged: false,
        }
    }
}

fn get(map: &mut Sources<u8>, key: u64, memory: &Memory) -> Result<Arc<u8>, Error> {
    map.get(key, memory, |guest| {
        let mut code = [0; 512];
        guest
            .read(key, &mut code[..8])
            .and_then(|()| guest.read(key, &mut code))
            .map_err(|e| Error::Guest(e.to_string()))?;
        Ok(code[0])
    })
}

fn start(limit: usize, indexed: bool, replay: Option<&str>) -> Sources<u8> {
    let mut map = Sources::new(limit);
    map.0 = Store::select(limit, &Kind::Draw, indexed.then_some("1"));
    map.2 = Trace::selected(Kind::Draw, Some("1"));
    map.2
        .as_mut()
        .expect("trace")
        .enable_replay(limit, indexed, replay);
    map
}

fn output(map: &Sources<u8>) -> String {
    let mut out = Vec::new();
    let trace = map.2.as_ref().expect("trace");
    trace.write_replay(&mut out).expect("report");
    String::from_utf8(out).expect("text")
}

#[test]
fn identical_guest_access_refresh_on_failed_remake_and_shared_partial_bytes() {
    for indexed in [false, true] {
        for replay in [None, Some("1")] {
            let mut map = start(2, indexed, replay);
            let mut memory = Memory::default();
            let a = get(&mut map, 1, &memory).expect("first");
            get(&mut map, 2, &memory).expect("second");
            memory.byte = 1;
            memory.fail = 7; // Changed, prefix succeeds, then full read fails.
            assert!(get(&mut map, 1, &memory).is_err());
            memory.byte = 0;
            get(&mut map, 3, &memory).expect("evict second");
            assert!(Arc::ptr_eq(&a, &get(&mut map, 1, &memory).expect("kept")));
            memory.byte = 2;
            let changed = get(&mut map, 1, &memory).expect("changed");
            assert_eq!(*changed, 2);
            memory.fail = 14; // Validation fails, but remake succeeds.
            let remade = get(&mut map, 1, &memory).expect("read failed");
            assert!(!Arc::ptr_eq(&changed, &remade));
            assert_eq!(memory.reads.into_inner(), 16);
            assert_eq!(memory.looks.into_inner(), 4);
            let text = output(&map);
            if replay.is_none() {
                assert!(text.is_empty());
                continue;
            }
            assert!(text.contains("lookups=7 hits=1 present=4 shadow_present=4"));
            assert!(text.contains("attempts=6 absent=3 changed=2 read_failed=1 failed=1"));
            assert!(text.contains("inserted=3 shadow_inserted=3 replaced=2 shadow_replaced=2"));
            assert!(text.contains("evicted=1 shadow_evicted=1"));
            assert!(text.contains("shared_bytes=2608 paired_bytes=2608"));
            assert!(text.ends_with("rows_match=1 valid=1\n"));
        }
    }
}

#[test]
fn wrong_order_detected_even_when_eviction_counts_match_and_primary_stays_correct() {
    let memory = Memory::default();
    let mut map = start(2, false, Some("1"));
    get(&mut map, 1, &memory).expect("a");
    let b = get(&mut map, 2, &memory).expect("b");
    let trace = map.2.as_mut().expect("trace");
    let replay = trace.replay.as_mut().expect("replay");
    assert!(matches!(replay.shadow, Store::Indexed(_)));
    replay.shadow.get(&1).expect("extra refresh");
    get(&mut map, 3, &memory).expect("evicts different victims");
    let text = output(&map);
    assert!(text.contains("evicted=1 shadow_evicted=1"));
    assert!(text.contains("presence_errors=0 action_errors=0 victim_errors=1"));
    assert!(text.ends_with("valid=0\n"));
    let kept = get(&mut map, 2, &memory).expect("primary hit");
    assert!(Arc::ptr_eq(&b, &kept));
    get(&mut map, 1, &memory).expect("primary inserts; shadow replaces");
    let text = output(&map);
    assert!(text.contains("presence_errors=2 action_errors=1 victim_errors=2"));
    assert!(text.contains("shared_bytes=2080 paired_bytes=1560"));
    assert!(text.ends_with("valid=0\n"));
}

#[test]
fn exact_opt_in_draw_only_and_incomplete_rows_fail_closed() {
    for kind in [Kind::Fetch, Kind::Compute] {
        let mut trace = Trace::selected(kind, Some("1")).expect("trace");
        trace.enable_replay(1, false, Some("1"));
        assert!(trace.replay.is_none());
    }
    for wrong in [None, Some("0"), Some("true"), Some("1 ")] {
        assert!(output(&start(1, false, wrong)).is_empty());
    }
    let mut map = start(0, true, Some("1"));
    let memory = Memory::default();
    for _ in 0..32 {
        get(&mut map, 1, &memory).expect("no capacity");
    }
    assert!(output(&map).contains("evicted=32 shadow_evicted=32"));
    assert!(output(&map).ends_with("valid=1\n"));
    let trace = map.2.as_mut().expect("trace");
    let replay = trace.replay.as_ref().expect("shadow");
    assert!(matches!(replay.shadow, Store::Scan(_)));
    trace.rows[0].bytes += 1;
    assert!(output(&map).ends_with("rows_match=0 valid=0\n"));
    let trace = map.2.as_mut().expect("trace");
    trace.rows[0].bytes -= 1;
    trace.dropped = 1;
    assert!(output(&map).ends_with("rows_match=0 valid=0\n"));
}

#[test]
fn scan_primary_tracks_thrash_and_hits_from_empty_without_extra_reads() {
    let capacity = crate::constants::KEPT_PROGRAMS;
    let mut map = start(capacity, false, Some("1"));
    let memory = Memory::default();
    let loads = 4 * (capacity + 1);
    for i in 0..loads {
        let key = (i % (capacity + 1)) as u64;
        let made = get(&mut map, key, &memory).expect("made");
        let kept = get(&mut map, key, &memory).expect("validated");
        assert!(Arc::ptr_eq(&made, &kept));
    }
    assert_eq!(memory.reads.into_inner(), 3 * loads);
    assert_eq!(memory.looks.into_inner(), loads);
    let text = output(&map);
    let victims = loads - capacity;
    assert!(text.contains(&format!("lookups={} hits={loads}", 2 * loads)));
    assert!(text.contains(&format!("evicted={victims} shadow_evicted={victims}")));
    assert!(text.contains(&format!("shared_bytes={}", loads * 520)));
    assert!(text.ends_with("rows_match=1 valid=1\n"));
}

#[path = "draw_replay_cost.rs"]
mod cost;
