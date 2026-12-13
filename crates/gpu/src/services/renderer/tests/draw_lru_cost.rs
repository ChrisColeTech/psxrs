//! Release-only CPU comparison. Time the whole warm source path, never assert on time.

#![allow(clippy::expect_used)]

use super::super::{Error, GuestAccess, RegistryError, Sources};
use super::*;
use crate::constants::KEPT_PROGRAMS;
use os::watch::{Stamp, Watched};
use std::hint::black_box;

struct Stable;

impl GuestAccess for Stable {
    fn read(&self, address: u64, bytes: &mut [u8]) -> Result<(), RegistryError> {
        bytes.fill(address as u8);
        Ok(())
    }

    fn write(&self, _: u64, _: &[u8]) -> Result<(), RegistryError> {
        unreachable!("read only")
    }

    fn watch(&self, _: u64, _: u64, since: Option<Stamp>) -> Watched {
        Watched {
            stamp: Some(Stamp {
                epoch: 1,
                layout: 0,
            }),
            unchanged: since.is_some(),
        }
    }
}

fn load(guest: &dyn GuestAccess, address: u64) -> Result<u64, Error> {
    let mut code = [0; 1280];
    guest
        .read(address, &mut code[..8])
        .and_then(|()| guest.read(address, &mut code))
        .map_err(|e| Error::Guest(e.to_string()))?;
    Ok(address.rotate_left(8) | u64::from(code[1279]))
}

fn run(keys: &[u64], indexed: Option<&str>) -> (Duration, usize, u64) {
    let mut map = Sources::new(KEPT_PROGRAMS);
    map.0 = Store::select(KEPT_PROGRAMS, &Kind::Draw, indexed);
    for _ in 0..2 {
        for key in 0..KEPT_PROGRAMS as u64 {
            map.get(key, &Stable, |guest| load(guest, key))
                .expect("warm");
        }
    }
    let mut made = 0;
    let mut checksum = 0_u64;
    let start = Instant::now();
    for &key in black_box(keys) {
        let value = map
            .get(key, &Stable, |guest| {
                made += 1;
                load(guest, key)
            })
            .expect("source");
        checksum = checksum.rotate_left(7) ^ *black_box(value);
    }
    (start.elapsed(), made, checksum)
}

#[test]
fn warm_source_abab() {
    let cap = KEPT_PROGRAMS as u64;
    for (name, count, misses) in [
        ("thrash", 200_000, 200_000),
        ("mixed", 1_000_000, 80_000),
        ("hot", 2_000_000, 0),
    ] {
        let keys: Vec<u64> = (0..count)
            .map(|i| match name {
                "thrash" => (cap + i) % (cap + 1),
                "mixed" if i % 25 < 2 => cap + i,
                "mixed" => cap - 256 + (i * 73 % 256),
                _ => i * 73 % cap,
            })
            .collect();
        let expected = keys.iter().fold(0_u64, |acc, &key| {
            acc.rotate_left(7) ^ ((key << 8) | (key & 255))
        });
        for setting in [None, Some("1"), None, Some("1")] {
            let (elapsed, made, checksum) = run(&keys, setting);
            assert_eq!((made, checksum), (misses, expected));
            let mode = if setting.is_some() { "ring" } else { "scan" };
            let ns = elapsed.as_nanos() as f64 / count as f64;
            eprintln!("draw_lru {name} {mode} n={count} made={made} ns/op={ns:.2} {elapsed:?}");
        }
    }
}
