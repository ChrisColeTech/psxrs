#![allow(clippy::expect_used)]

use super::{DUMP_FROM, is_saved, memory};
use crate::{Args, RegistryError};

#[test]
fn eight_buffers_are_saved_from_the_one_named() {
    let saved = |wanted: &str| -> Vec<u32> {
        (0..60)
            .filter(|submit| is_saved(*submit, wanted) == Ok(true))
            .collect()
    };
    assert_eq!(saved("0"), (0..8).collect::<Vec<_>>());
    assert_eq!(saved("41"), (41..49).collect::<Vec<_>>());
    let error = is_saved(0, "first").expect_err("not a number");
    assert_eq!(error.import, DUMP_FROM);
    assert!(error.detail.contains("first"), "{error}");
}

/// Memory whose only readable addresses are from `0x1000` up, where each byte is 7.
struct Sevens;

impl Args for Sevens {
    fn integer(&self, _: usize) -> Option<u64> {
        None
    }

    fn xmm(&self, _: usize) -> Option<u128> {
        None
    }

    fn stack(&self, _: usize) -> Option<u64> {
        None
    }

    fn read_memory(&self, address: u64, bytes: &mut [u8]) -> Result<(), RegistryError> {
        if address < 0x1000 {
            return Err(RegistryError::new("test", "read", "outside"));
        }
        bytes.fill(7);
        Ok(())
    }
}

#[test]
fn an_unreadable_range_is_reported_and_the_next_one_is_read() {
    let read = memory(&Sevens, "800:10,1004:4").expect("the ranges are well formed");
    assert_eq!((read[0].0, read[1].0), (0x800, 0x1004));
    let error = read[0].1.as_ref().expect_err("outside the memory");
    assert!(error.to_string().contains("outside"), "{error}");
    assert_eq!(read[1].1, Ok(vec![7; 4]));
    assert!(memory(&Sevens, "1000").is_err());
}
