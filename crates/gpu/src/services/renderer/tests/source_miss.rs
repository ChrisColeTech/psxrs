#![allow(clippy::expect_used)]

use super::super::Sources;
use super::*;
use crate::constants::KEPT_PROGRAMS;
use os::RegistryError;
use os::watch::{Stamp, Watched};
use std::sync::Mutex;
use std::sync::atomic::AtomicU8;

#[derive(Default)]
struct Memory {
    byte: AtomicU8,
    reads: Mutex<Vec<(u64, usize)>>,
    watches: Mutex<Vec<Option<Stamp>>>,
    fail: Vec<usize>,
}

impl GuestAccess for Memory {
    fn read(&self, address: u64, into: &mut [u8]) -> Result<(), RegistryError> {
        let mut reads = self.reads.lock().expect("reads");
        reads.push((address, into.len()));
        if self.fail.contains(&reads.len()) {
            return Err(RegistryError::new("test", "read", "unmapped"));
        }
        into.fill(self.byte.load(Ordering::Relaxed));
        Ok(())
    }

    fn write(&self, _: u64, _: &[u8]) -> Result<(), RegistryError> {
        unreachable!("source load must not write")
    }

    fn watch(&self, _: u64, _: u64, since: Option<Stamp>) -> Watched {
        let mut watches = self.watches.lock().expect("watches");
        watches.push(since);
        let epoch = watches.len() as u64;
        Watched {
            stamp: Some(Stamp { epoch, layout: 0 }),
            unchanged: false,
        }
    }
}

fn load(memory: &dyn GuestAccess) -> Result<u8, Error> {
    let mut all = [0; 512];
    memory
        .read(0, &mut all[..8])
        .and_then(|()| memory.read(0, &mut all))
        .map_err(|error| Error::Guest(error.to_string()))?;
    Ok(all[0])
}

#[test]
fn draw_lru_dirty_equal_changed_and_failed_reads_preserve_the_guest_sequence() {
    let run = |setting, indexed| {
        // After a dirty-equal hit and a change, fail validation once, then both
        // validation and the full load. The old value must still be in the map.
        let memory = Memory {
            fail: vec![7, 10, 12],
            ..Memory::default()
        };
        let mut map = Sources::new(1);
        map.0 = Store::select(1, &Kind::Draw, indexed);
        map.2 = Trace::selected(Kind::Draw, setting);
        let mut get = || map.get(0, &memory, load);
        let first = get().expect("first");
        assert!(Arc::ptr_eq(&first, &get().expect("equal")));
        memory.byte.store(99, Ordering::Relaxed);
        let changed = get().expect("change");
        assert_eq!((*first, *changed), (0, 99));
        let recovered = get().expect("reload after failed compare");
        assert!(!Arc::ptr_eq(&changed, &recovered));
        let error = get().expect_err("second load read failed").to_string();
        assert!(error.contains("unmapped"));
        assert!(Arc::ptr_eq(&recovered, &get().expect("old entry survives")));
        if let Some(trace) = &map.2 {
            let sum = |f: fn(&Row) -> u64| trace.rows.iter().map(f).sum::<u64>();
            assert_eq!(sum(|r| r.absent), 1);
            assert_eq!(sum(|r| r.changed), 1);
            assert_eq!(sum(|r| r.read_failed), 2);
            assert_eq!(sum(|r| r.make_failed), 1);
            assert_eq!(sum(|r| r.bytes), 3 * (8 + 512) + 8);
            assert_eq!(sum(|r| r.replaced), 2);
            assert_eq!(sum(|r| r.evictions + r.quick), 0);
        }
        let reads = memory.reads.into_inner().expect("reads");
        let watches = memory.watches.into_inner().expect("watches");
        (error, reads, watches)
    };
    let off = run(None, None);
    assert_eq!(off, run(Some("1"), None));
    assert_eq!(off, run(None, Some("1")));
    assert_eq!(off, run(Some("1"), Some("1")));
    let sizes: Vec<_> = off.1.iter().map(|(_, size)| *size).collect();
    assert_eq!(
        sizes,
        [8, 512, 512, 512, 8, 512, 512, 8, 512, 512, 8, 512, 512]
    );
    assert_eq!(off.2.len(), 5);
    assert_eq!(off.2[1].expect("stamp after equal").epoch, 1);
}

#[test]
fn draw_lru_mixed_sources_preserve_load_identity_errors_reads_and_watches() {
    let run = |indexed, setting| {
        let memory = Memory {
            fail: (11..20_000).step_by(37).collect(),
            ..Memory::default()
        };
        let mut map = Sources::new(17);
        map.0 = Store::select(17, &Kind::Draw, indexed);
        map.2 = Trace::selected(Kind::Draw, setting);
        let mut seed = 7_u32;
        let mut results = Vec::new();
        for i in 0..4096 {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            let address = u64::from(seed >> 16) % 23;
            memory.byte.store((i / 59) as u8, Ordering::Relaxed);
            // The insertion number distinguishes a hit from any remake of equal bytes.
            let result = map.get(address, &memory, |guest| {
                let mut all = [0; 512];
                guest
                    .read(address, &mut all[..8])
                    .and_then(|()| guest.read(address, &mut all))
                    .map_err(|e| Error::Guest(e.to_string()))?;
                Ok((i, all[0]))
            });
            results.push(result.map(|v| *v).map_err(|e| e.to_string()));
        }
        let reads = memory.reads.into_inner().expect("reads");
        let watches = memory.watches.into_inner().expect("watches");
        (results, reads, watches)
    };
    let scan = run(None, None);
    assert!(scan.0.iter().any(Result::is_err));
    assert!(!scan.2.is_empty());
    assert_eq!(scan, run(Some("1"), None));
    assert_eq!(scan, run(Some("1"), Some("1")));
}

#[test]
fn cyclic_sources_at_and_just_over_capacity() {
    for count in [KEPT_PROGRAMS, KEPT_PROGRAMS + 1] {
        let run = |setting| {
            let mut map = Sources::new(KEPT_PROGRAMS);
            map.2 = Trace::selected(Kind::Compute, setting);
            let memory = Memory::default();
            let mut made = Vec::new();
            for i in 0..count * 2 {
                let address = (i % count) as u64;
                let got = map.get(address, &memory, |_| {
                    made.push(address);
                    Ok(address)
                });
                assert_eq!(*got.expect("loaded"), address);
            }
            if let Some(trace) = &map.2 {
                let sum = |f: fn(&Row) -> u64| trace.rows.iter().map(f).sum::<u64>();
                let extra = count > KEPT_PROGRAMS;
                assert_eq!(sum(|r| r.absent), made.len() as u64);
                assert_eq!(sum(|r| r.evictions), (made.len() - KEPT_PROGRAMS) as u64);
                assert_eq!(sum(|r| r.quick), if extra { count as u64 } else { 0 });
                assert!(trace.rows.iter().all(|r| r.search <= r.insert));
                assert_eq!(sum(|r| r.expired), sum(|r| r.evictions).saturating_sub(64));
            }
            made
        };
        let off = run(None);
        assert_eq!(off, run(Some("1")));
        let cycles = if count == KEPT_PROGRAMS { 1 } else { 2 };
        assert_eq!(off.len(), cycles * count);
    }
}

#[test]
fn refresh_selects_actual_victim_and_history_is_private_and_bounded() {
    let mut map = Sources::new(2);
    map.2 = Trace::selected(Kind::Fetch, Some("1"));
    let mut other = Sources::new(2);
    other.2 = Trace::selected(Kind::Draw, Some("1"));
    let memory = Memory::default();
    let get = |map: &mut Sources<u64>, at| map.get(at, &memory, |_| Ok(at)).expect("load");
    let first = get(&mut map, 1);
    get(&mut map, 2);
    get(&mut map, 1);
    get(&mut map, 3);
    assert!(Arc::ptr_eq(&first, &get(&mut map, 1)));
    get(&mut other, 2);
    get(&mut map, 2);
    for at in 4..(SOURCE_RECENT + 10) as u64 {
        get(&mut map, at);
    }
    assert!(!Arc::ptr_eq(&first, &get(&mut map, 1)));
    let trace = map.2.as_ref().expect("fetch");
    assert_eq!(trace.recent.len(), SOURCE_RECENT);
    assert_eq!(trace.rows.iter().map(|r| r.quick).sum::<u64>(), 1);
    assert_eq!(other.2.as_ref().expect("draw").rows[0].quick, 0);
}

#[test]
fn sparse_clock_edges_overflow_and_coverage_are_reported_without_keys() {
    for setting in [None, Some(""), Some("0"), Some("true"), Some("1 ")] {
        assert!(Trace::selected(Kind::Draw, setting).is_none());
    }
    let mut trace = Trace::selected(Kind::Fetch, Some("1")).expect("enabled");
    trace.recent.push_back(0xdead_beef);
    let tick = Duration::from_millis(SOURCE_BUCKET_MS);
    for i in 1..=SOURCE_BUCKETS as u32 {
        let end = tick * (2 * i);
        let row = trace.row(end - Duration::from_nanos(1), end).expect("room");
        row.absent += 1;
    }
    let last = tick * (2 * SOURCE_BUCKETS as u32);
    assert!(trace.row(last, last).is_some(), "same bucket still fits");
    assert!(trace.row(last, last + tick).is_none());
    let mut bytes = Vec::new();
    trace
        .write_to(&mut bytes, Trace::finish_time())
        .expect("write");
    let text = String::from_utf8(bytes).expect("text");
    assert_eq!(text.lines().count(), SOURCE_BUCKETS + 2);
    assert!(text.contains("kind=Fetch unix_ns="));
    assert!(text.contains("seq=0 bucket=2 first_ns=499999999 last_ns=500000000"));
    assert!(text.contains("rows=4096 dropped=1 elapsed_ns="));
    assert!(!text.contains("deadbeef") && !text.contains("=3735928559 "));
}
