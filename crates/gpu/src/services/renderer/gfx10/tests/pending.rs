#![allow(clippy::expect_used)]

//! Waiting clears over plain memory and a fake count source: no device. What a settled clear
//! proves is what an alone clear proved; a waiting one proves nothing.

use std::collections::HashMap;
use std::sync::Mutex;

use os::{GuestAccess, RegistryError};

use super::{Counts, Pending, covered};
use crate::model::Error;
use crate::model::gfx10::surfaces::{DEPTH_BLOCKS, Format, Layout, Target};
use crate::services::renderer::gfx10::htile::{Cleared, read};

const POINT: u64 = 3;
/// 64 x 32 texels.
const FULL: u64 = 64 * 32;

fn target(index: u64) -> Target {
    Target {
        address: 0x1_0000 * (index + 1),
        layout: Layout {
            width: 64,
            height: 32,
            swizzle: DEPTH_BLOCKS,
            format: Format::Depth(3),
            htile: 0x80_0000 + 0x1000 * index,
            stencil: 0x40_0000 + 0x1_0000 * index,
            levels: 1,
            level: 0,
        },
    }
}

struct Memory(Mutex<Vec<u8>>);

impl GuestAccess for Memory {
    fn read(&self, address: u64, bytes: &mut [u8]) -> Result<(), RegistryError> {
        let held = self.0.lock().expect("bytes");
        let at = (address - 0x80_0000) as usize;
        let found = held.get(at..at + bytes.len());
        bytes.copy_from_slice(found.ok_or_else(|| RegistryError::new("t", "m", "not mapped"))?);
        Ok(())
    }

    fn write(&self, _: u64, _: &[u8]) -> Result<(), RegistryError> {
        unreachable!("HTILE is never written")
    }
}

fn memory() -> Memory {
    Memory(Mutex::new((0..0x2_0000).map(|at| (at / 3) as u8).collect()))
}

/// Counts by token, and how many batches it finished.
#[derive(Default)]
struct Device {
    counts: HashMap<u64, u64>,
    finished: usize,
}

impl Counts for Device {
    fn finish(&mut self) -> Result<(), Error> {
        self.finished += 1;
        Ok(())
    }
    fn count(&mut self, token: u64) -> Option<u64> {
        self.counts.remove(&token)
    }
}

fn queue(cleared: &mut Cleared, memory: &Memory, index: u64, one: bool) {
    let target = target(index);
    let before = read(&target, memory);
    let token = index + 100;
    let (point, pending) = (
        POINT,
        Pending {
            target,
            point: POINT,
            before,
            token,
            one,
        },
    );
    assert_eq!(pending.point, point);
    cleared.queue(pending);
}

#[test]
fn twelve_waiting_clears_settle_in_one_finish_with_their_own_counts() {
    let (memory, mut cleared, mut device) = (memory(), Cleared::default(), Device::default());
    for index in 0..12 {
        queue(&mut cleared, &memory, index, true);
        device.counts.insert(index + 100, FULL);
        assert!(cleared.waits_on(target(index).address));
        // Waiting proves nothing yet.
        assert!(cleared.check(&target(index), POINT, &memory).is_err());
    }
    cleared.settle(&mut device, &memory).expect("settled");
    assert_eq!(device.finished, 1);
    for index in 0..12 {
        assert!(!cleared.waits_on(target(index).address));
        assert!(
            cleared.check(&target(index), POINT, &memory).is_ok(),
            "{index}"
        );
    }
    // Nothing waits: settling again finishes nothing.
    cleared.settle(&mut device, &memory).expect("nothing");
    assert_eq!(device.finished, 1);
}

#[test]
fn a_partial_missing_or_unshaped_clear_proves_no_coverage() {
    let (memory, mut cleared, mut device) = (memory(), Cleared::default(), Device::default());
    queue(&mut cleared, &memory, 0, true);
    device.counts.insert(100, FULL - 1);
    queue(&mut cleared, &memory, 1, true);
    queue(&mut cleared, &memory, 2, false);
    device.counts.insert(102, FULL);
    cleared.settle(&mut device, &memory).expect("settled");
    for index in 0..3 {
        let error = cleared
            .check(&target(index), POINT, &memory)
            .expect_err("refused");
        assert!(
            error.to_string().contains("no draw has cleared in full"),
            "{error}"
        );
    }
    assert!(covered(true, &target(0), Some(FULL)));
    assert!(!covered(true, &target(0), None));
}

/// The HTILE is read again when the clear settles; a change while it waited is found then.
#[test]
fn htile_that_changes_while_a_clear_waits_refuses_its_tests() {
    let (memory, mut cleared, mut device) = (memory(), Cleared::default(), Device::default());
    queue(&mut cleared, &memory, 0, true);
    device.counts.insert(100, FULL);
    memory.0.lock().expect("bytes")[7] ^= 0xff;
    cleared.settle(&mut device, &memory).expect("settled");
    let error = cleared
        .check(&target(0), POINT, &memory)
        .expect_err("refused");
    assert!(
        error.to_string().contains("changed during the clear"),
        "{error}"
    );
}

/// A later full clear of the same surface, settled after an earlier one, is the record.
#[test]
fn clears_settle_in_queue_order() {
    let (memory, mut cleared, mut device) = (memory(), Cleared::default(), Device::default());
    let target = target(0);
    let before = read(&target, &memory);
    let early = Pending {
        target,
        point: POINT,
        before: before.clone(),
        token: 1,
        one: true,
    };
    let late = Pending {
        target,
        point: POINT + 1,
        before,
        token: 2,
        one: true,
    };
    cleared.queue(early);
    cleared.queue(late);
    device.counts.extend([(1, FULL), (2, FULL)]);
    cleared.settle(&mut device, &memory).expect("settled");
    // Had the early one won, a test at the later point would be refused.
    assert!(cleared.check(&target, POINT + 1, &memory).is_ok());
    let error = cleared
        .check(&target, POINT + 2, &memory)
        .expect_err("later point");
    assert!(error.to_string().contains("1 of them"), "{error}");
}
