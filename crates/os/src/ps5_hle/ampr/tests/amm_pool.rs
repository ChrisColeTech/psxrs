use std::sync::Mutex;

use super::*;
use crate::RegistryError;
use crate::mapper::AMM_BASE;

/// Records what the pool asks of the backend.
#[derive(Default)]
struct Calls(Mutex<Vec<(&'static str, u64, u64, u32)>>);

impl Calls {
    fn push(&self, call: (&'static str, u64, u64, u32)) -> Result<(), RegistryError> {
        self.0.lock().expect("calls").push(call);
        Ok(())
    }

    fn take(&self) -> Vec<(&'static str, u64, u64, u32)> {
        std::mem::take(&mut self.0.lock().expect("calls"))
    }
}

impl GuestMapper for Calls {
    fn map(&self, address: u64, size: u64, protection: u32) -> Result<(), RegistryError> {
        self.push(("map", address, size, protection))
    }

    fn unmap(&self, address: u64, size: u64) -> Result<(), RegistryError> {
        self.push(("unmap", address, size, 0))
    }

    fn protect(&self, address: u64, size: u64, protection: u32) -> Result<(), RegistryError> {
        self.push(("protect", address, size, protection))
    }
}

const A: u64 = AMM_BASE;

fn run(pool: &mut Pool, calls: &Calls, kind: AmmKind, (at, size): (u64, u64), p: u32) -> u64 {
    execute(pool, calls, (kind, at, size), p)
}

/// MapAsPrt marks the range; AllocatePaForPrt maps its unbacked runs from the pool first fit
/// (CPU read-write, GPU read: 0x13), a second one protects what is backed and maps only the
/// rest; UnmapToPrt unmaps and gives the backing back; a range the pool cannot cover is EAGAIN
/// with nothing taken; a range that is not PRT, unaligned or outside the window is EINVAL.
#[test]
fn prt_ranges_take_and_give_back_backing() {
    let (mut pool, calls) = (Pool::default(), Calls::default());
    pool.give(0x10_0000, 4 * PAGE);
    pool.give(0x40_0000, 4 * PAGE);
    assert_eq!(
        run(&mut pool, &calls, AmmKind::MapAsPrt, (A, 16 * PAGE), 0),
        0
    );
    assert_eq!(calls.take(), [], "nothing was backed, so nothing to unmap");
    let rw = 0x13;
    let range = (A + PAGE, 2 * PAGE);
    assert_eq!(
        run(&mut pool, &calls, AmmKind::AllocatePaForPrt, range, rw),
        0
    );
    assert_eq!(calls.take(), [("map", A + PAGE, 2 * PAGE, 0x13)]);
    assert_eq!(pool.free_bytes(), 6 * PAGE);
    let range = (A, 6 * PAGE);
    assert_eq!(
        run(&mut pool, &calls, AmmKind::AllocatePaForPrt, range, 0x11),
        0
    );
    let expected = [
        ("map", A, PAGE, 0x11),
        ("protect", A + PAGE, 2 * PAGE, 0x11),
        ("map", A + 3 * PAGE, 3 * PAGE, 0x11),
    ];
    assert_eq!(calls.take(), expected);
    assert_eq!(pool.free_bytes(), 2 * PAGE);
    let range = (A + 8 * PAGE, 4 * PAGE);
    let code = run(&mut pool, &calls, AmmKind::AllocatePaForPrt, range, rw);
    assert_eq!(code, TRY_AGAIN);
    assert_eq!((calls.take(), pool.free_bytes()), (vec![], 2 * PAGE));
    let range = (A + 2 * PAGE, 2 * PAGE);
    assert_eq!(run(&mut pool, &calls, AmmKind::UnmapToPrt, range, 0), 0);
    assert_eq!(calls.take(), [("unmap", A + 2 * PAGE, 2 * PAGE, 0)]);
    assert_eq!(pool.free_bytes(), 4 * PAGE);
    let outside = (A + 20 * PAGE, PAGE);
    let code = run(&mut pool, &calls, AmmKind::AllocatePaForPrt, outside, rw);
    assert_eq!(code, INVALID, "not a PRT range");
    let below = run(&mut pool, &calls, AmmKind::MapAsPrt, (A - PAGE, PAGE), 0);
    let unaligned = run(&mut pool, &calls, AmmKind::MapAsPrt, (A + 1, PAGE), 0);
    assert_eq!((below, unaligned), (INVALID, INVALID));
}

/// The backing a split range keeps is the part outside what was given back.
#[test]
fn a_partial_release_keeps_the_rest_backed() {
    let (mut pool, calls) = (Pool::default(), Calls::default());
    pool.give(0, 8 * PAGE);
    run(&mut pool, &calls, AmmKind::MapAsPrt, (A, 8 * PAGE), 0);
    run(
        &mut pool,
        &calls,
        AmmKind::AllocatePaForPrt,
        (A, 8 * PAGE),
        0x3,
    );
    assert_eq!(pool.free_bytes(), 0);
    run(
        &mut pool,
        &calls,
        AmmKind::UnmapToPrt,
        (A + 2 * PAGE, 3 * PAGE),
        0,
    );
    assert_eq!(pool.backed_in(A, 8 * PAGE).len(), 2);
    assert_eq!(
        pool.backed_in(A + 5 * PAGE, PAGE),
        [(A + 5 * PAGE, PAGE, 5 * PAGE)]
    );
    assert_eq!(
        pool.free.iter().collect::<Vec<_>>(),
        [(&(2 * PAGE), &(3 * PAGE))]
    );
}

/// AMPR and ACP access is CPU access; execute is not a valid bit.
#[test]
fn amm_protection_becomes_guest_protection() {
    assert_eq!(guest_protection(0x40), 0x1);
    assert_eq!(guest_protection(0x200 | 0x10), 0x13);
    assert_eq!(guest_protection(0x22), 0x22);
    assert_eq!(VALID & 0x4, 0);
}
