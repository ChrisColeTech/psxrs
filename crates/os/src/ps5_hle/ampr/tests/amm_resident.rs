#![allow(clippy::expect_used)]

//! Which ranges are partially resident: inside one range the title mapped as PRT, whether or
//! not its pages have backing yet. Memory the pool never saw is not.

use std::sync::{Arc, Mutex, Weak};

use super::resident_in;
use crate::mapper::AMM_BASE;
use crate::ps5_hle::ampr::amm_pool::{PAGE, Pool, execute};
use crate::ps5_hle::ampr::buffer::AmmKind;
use crate::{GuestMapper, RegistryError};

struct Nothing;

impl GuestMapper for Nothing {
    fn map(&self, _: u64, _: u64, _: u32) -> Result<(), RegistryError> {
        Ok(())
    }

    fn unmap(&self, _: u64, _: u64) -> Result<(), RegistryError> {
        Ok(())
    }

    fn protect(&self, _: u64, _: u64, _: u32) -> Result<(), RegistryError> {
        Ok(())
    }
}

#[test]
fn a_range_inside_a_prt_range_is_partially_resident_and_nothing_else_is() {
    let pool = Arc::new(Mutex::new(Pool::default()));
    let at = AMM_BASE + 0x40 * PAGE;
    let code = {
        let mut held = pool.lock().expect("pool");
        execute(&mut held, &Nothing, (AmmKind::MapAsPrt, at, 16 * PAGE), 0)
    };
    assert_eq!(code, 0);
    let weak = Arc::downgrade(&pool);
    assert!(resident_in(&weak, at, 16 * PAGE), "all of it");
    assert!(resident_in(&weak, at + 3 * PAGE, 2 * PAGE), "a part");
    assert!(!resident_in(&weak, at, 17 * PAGE), "past its end");
    assert!(!resident_in(&weak, at - PAGE, 2 * PAGE), "before its start");
    assert!(!resident_in(&weak, at + 64 * PAGE, PAGE), "another range");
    drop(pool);
    assert!(!resident_in(&weak, at, PAGE), "the pool is gone");
    assert!(!resident_in(&Weak::new(), at, PAGE), "no pool yet");
}
