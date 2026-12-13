#![allow(clippy::expect_used)]

use super::super::{Error, GuestAccess, RegistryError, Sources, Trace};
use super::*;
use crate::constants::KEPT_PROGRAMS;
use std::sync::atomic::{AtomicU8, Ordering};

#[test]
fn only_exact_draw_switch_selects_the_ring() {
    for kind in [Kind::Draw, Kind::Fetch, Kind::Compute] {
        for value in [None, Some("0"), Some("true"), Some("1 "), Some("1")] {
            let map = Store::<u64>::select(1, &kind, value);
            assert_eq!(
                matches!(map, Store::Indexed(_)),
                matches!(kind, Kind::Draw) && value == Some("1")
            );
        }
    }
}

fn check_ring(map: &Store<usize>, limit: usize) {
    let Store::Indexed(ring) = map else {
        panic!("expected indexed");
    };
    assert_eq!(ring.slots.capacity(), limit);
    assert_eq!(ring.slots.len(), ring.index.len());
    assert!(ring.index.len() <= limit);
    let mut at = ring.oldest;
    for i in 0..ring.slots.len() {
        assert_eq!(at == ring.oldest, i == 0);
        let slot = &ring.slots[at];
        assert_eq!(ring.index[&slot.key], at);
        assert_eq!(ring.slots[slot.next].prev, at);
        at = slot.next;
    }
    assert_eq!(at, ring.oldest);
}

/// Compare every hit and reported victim to the actual scan, including
/// replacement without get and failed rebuild (get without insertion).
fn compare(limit: usize, keys: impl Iterator<Item = (u64, bool, bool)>) -> Vec<u64> {
    let mut scan = Store::select(limit, &Kind::Draw, None);
    let mut ring = Store::select(limit, &Kind::Draw, Some("1"));
    let mut victims = Vec::new();
    for (i, (key, lookup, insert)) in keys.enumerate() {
        if lookup {
            assert_eq!(scan.get(&key), ring.get(&key), "step {i}");
        }
        if insert {
            let mut a = Vec::new();
            let mut b = Vec::new();
            let x = scan.add_observed(key, i, Some(&mut |k, _| a.push(*k)));
            let y = ring.add_observed(key, i, Some(&mut |k, _| b.push(*k)));
            assert_eq!(x, y);
            assert_eq!(a, b, "step {i}");
            victims.extend(b);
        }
        if limit < 128 || i % 257 == 0 {
            check_ring(&ring, limit);
        }
    }
    check_ring(&ring, limit);
    victims
}

#[test]
fn randomized_refresh_replacement_and_observed_eviction_stay_bounded() {
    for limit in [0, 1, 2, 3, 31, 97] {
        let mut seed = 0x239a_3456_u64;
        let stream = (0..16_384).map(|_| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed % 113, seed & 256 != 0, seed & 512 != 0)
        });
        let victims = compare(limit, stream);
        assert!(!victims.is_empty());
    }
}

#[test]
fn cyclic_capacity_and_one_over_have_exact_victims() {
    assert_eq!(KEPT_PROGRAMS, 1024);
    for n in [KEPT_PROGRAMS, KEPT_PROGRAMS + 1] {
        let stream = (0..3 * n).map(|i| ((i % n) as u64, true, i < n || n > KEPT_PROGRAMS));
        let victims = compare(KEPT_PROGRAMS, stream);
        if n == KEPT_PROGRAMS {
            assert!(victims.is_empty());
        } else {
            let expected: Vec<_> = (0..3 * n - KEPT_PROGRAMS).map(|i| (i % n) as u64).collect();
            assert_eq!(victims, expected);
        }
    }
}

struct Memory(AtomicU8);

impl GuestAccess for Memory {
    fn read(&self, _: u64, bytes: &mut [u8]) -> Result<(), RegistryError> {
        bytes.fill(self.0.load(Ordering::Relaxed));
        Ok(())
    }

    fn write(&self, _: u64, _: &[u8]) -> Result<(), RegistryError> {
        unreachable!("read only")
    }
}

#[test]
fn failed_remake_refreshes_before_validation_and_retains_identity() {
    for indexed in [None, Some("1")] {
        let memory = Memory(AtomicU8::new(0));
        let mut sources = Sources::new(2);
        sources.0 = Store::select(2, &Kind::Draw, indexed);
        sources.2 = Trace::selected(Kind::Draw, Some("1"));
        let mut get = |key| {
            sources.get(key, &memory, |guest| {
                let mut byte = [0];
                guest.read(key, &mut byte).expect("read");
                if byte[0] != 0 {
                    return Err(Error::Guest("remake failed".into()));
                }
                Ok(key)
            })
        };
        let a = get(1).expect("a");
        let b = get(2).expect("b");
        memory.0.store(1, Ordering::Relaxed);
        assert!(get(1).is_err());
        memory.0.store(0, Ordering::Relaxed);
        get(3).expect("evict b");
        assert!(Arc::ptr_eq(&a, &get(1).expect("a survived")));
        assert!(!Arc::ptr_eq(&b, &get(2).expect("new b")));
        let mut out = Vec::new();
        sources
            .2
            .as_ref()
            .expect("trace")
            .write_to(&mut out, Trace::finish_time())
            .expect("report");
        let text = String::from_utf8(out).expect("text");
        let sum = |name: &str| {
            text.split_whitespace()
                .filter_map(|word| word.strip_prefix(name))
                .map(|n| n.parse::<u64>().expect("number"))
                .sum::<u64>()
        };
        assert_eq!((sum("evictions="), sum("quick=")), (2, 1));
        assert_eq!((sum("make_failed="), sum("changed=")), (1, 1));
        assert!(sum("search_ns=") <= sum("insert_ns="));
    }
}
