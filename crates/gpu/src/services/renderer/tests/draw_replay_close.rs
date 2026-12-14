#![allow(clippy::expect_used)]

use super::super::sources::Kind;
use super::*;
use crate::constants::KEPT_PROGRAMS;
use os::{GuestAccess, RegistryError};

struct Zero;

impl GuestAccess for Zero {
    fn read(&self, _: u64, bytes: &mut [u8]) -> Result<(), RegistryError> {
        bytes.fill(0);
        Ok(())
    }

    fn write(&self, _: u64, _: &[u8]) -> Result<(), RegistryError> {
        unreachable!("read only")
    }
}

type Owner = (Modules, Codes);

fn maps_of(pair: &mut Owner) -> [Slot<'_>; 3] {
    slots(&mut pair.0, &mut pair.1)
}

#[test]
fn retained_report_once_and_busy_close_never_claims_success() {
    for busy in [true, false] {
        let mut pair = (Modules::new(true), Codes::default());
        let kinds = [Kind::Draw, Kind::Fetch, Kind::Compute];
        for (slot, kind) in maps_of(&mut pair).into_iter().zip(kinds) {
            *slot = Trace::selected(kind, Some("1"));
            slot.as_mut()
                .expect("trace")
                .enable_replay(KEPT_PROGRAMS, false, Some("1"));
        }
        let gate = SourceClose::attach(maps_of(&mut pair));
        assert!(pair.0.program(0xdead_beef, &Zero).is_err());
        let owner = Mutex::new(pair);
        let held = busy.then(|| owner.lock().expect("held"));
        let report = gate.collect(&owner, maps_of, |_| {}).expect("report");
        drop(held);
        let unlocked = owner.try_lock().expect("released before output");
        let mut out = Vec::new();
        report.emit(&mut out);
        drop(unlocked);
        let text = String::from_utf8(out).expect("text");
        if busy {
            assert_eq!(text, "source-miss incomplete reason=busy\n");
        } else {
            assert_eq!(text.matches("draw-replay ").count(), 1);
            assert!(text.contains("lookups=1 hits=0 present=0"));
            assert!(text.contains("failed=1 inserted=0"));
            assert!(text.contains("shared_bytes=8 paired_bytes=8"));
            assert!(text.contains("rows_match=1 valid=1\n"));
            assert!(!text.contains("3735928559") && !text.contains("deadbeef"));
        }
        assert!(gate.collect(&owner, maps_of, |_| {}).is_none());
        let mut held = owner.lock().expect("owner");
        assert!(maps_of(&mut held).iter().all(|s| s.is_none()));
    }
}
