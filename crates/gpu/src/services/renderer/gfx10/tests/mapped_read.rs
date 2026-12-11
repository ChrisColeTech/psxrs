#![allow(clippy::expect_used)]

//! A read of memory that is committed only in part: the pages with no view read as zeros.

use os::{GuestAccess, RegistryError};

use super::{PAGE, read_committed};

/// Memory with a view over `[0, mapped)` and nothing after, every byte its address's low byte.
struct Partial {
    mapped: u64,
}

impl GuestAccess for Partial {
    fn read(&self, address: u64, bytes: &mut [u8]) -> Result<(), RegistryError> {
        if address + bytes.len() as u64 > self.mapped {
            return Err(RegistryError::new(
                "test",
                "memory",
                "has no view (not mapped)",
            ));
        }
        for (offset, byte) in bytes.iter_mut().enumerate() {
            *byte = (address + offset as u64) as u8 | 1;
        }
        Ok(())
    }

    fn write(&self, _: u64, _: &[u8]) -> Result<(), RegistryError> {
        unreachable!("never written")
    }
}

#[test]
fn the_pages_without_a_view_read_as_zeros_and_the_others_as_they_are() {
    let memory = Partial { mapped: 3 * PAGE };
    // Starts inside the second page and runs past the mapped end by 2.5 pages.
    let (address, size) = (PAGE + 0x100, 4 * PAGE as usize);
    let mut bytes = vec![0xee; size];
    let missing = read_committed(&memory, &|_, _| true, address, &mut bytes).expect("partly");
    // Every page from the fourth on has no view; the third ends at the mapped end exactly.
    let first_missing = (3 * PAGE - address) as usize;
    assert_eq!(missing, (size - first_missing) as u64);
    assert!(bytes[..first_missing].iter().all(|byte| byte & 1 == 1));
    assert!(bytes[first_missing..].iter().all(|byte| *byte == 0));
}

#[test]
fn a_range_wholly_mapped_reads_whole_and_one_wholly_unmapped_is_the_error() {
    let memory = Partial { mapped: 4 * PAGE };
    let mut bytes = vec![0; PAGE as usize];
    let yes = |_, _| true;
    assert_eq!(
        read_committed(&memory, &yes, 0, &mut bytes).expect("whole"),
        0
    );
    let error = read_committed(&memory, &yes, 8 * PAGE, &mut bytes).expect_err("none mapped");
    assert!(error.to_string().contains("no view"), "{error}");
}

/// A range that is not partially resident keeps the error that names the page: the console
/// faults there, it doesn't read zeros.
#[test]
fn unmapped_pages_outside_a_partially_resident_range_are_refused() {
    let memory = Partial { mapped: 3 * PAGE };
    let mut bytes = vec![0; 4 * PAGE as usize];
    let asked = std::cell::Cell::new((0, 0));
    let no = |address, size| {
        asked.set((address, size));
        false
    };
    let error = read_committed(&memory, &no, PAGE, &mut bytes).expect_err("a hole");
    assert!(error.to_string().contains("no view"), "{error}");
    assert_eq!(
        asked.get(),
        (PAGE, 4 * PAGE),
        "the whole range is asked about"
    );
}
