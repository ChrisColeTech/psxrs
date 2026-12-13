use super::super::tests::answering;
use super::*;
use os::{GuestAccess, GuestMapper};
use std::cell::Cell;
use std::sync::atomic::{AtomicU32, Ordering};

const AT: u64 = 0x40_0000;

fn view() -> GuestSection {
    GuestSection {
        address: AT,
        size: MAP_PAGE,
        serial: 1,
        offset: 0,
    }
}

fn prepared<'a>(memory: &'a Access, target: &'a AtomicU32) -> ReleaseWord<'a> {
    memory
        .releases
        .as_ref()
        .unwrap()
        .prepare(
            AT,
            &memory.protections,
            || Some(view()),
            |_, word| {
                target.store(word, Ordering::Release);
                Ok(())
            },
        )
        .unwrap()
}

fn mapped() -> Access {
    let (mut access, _) = answering();
    access.releases = Some(Releases::default());
    access
        .protections
        .set(AT, MAP_PAGE, Protections::WRITE)
        .unwrap();
    access
}

#[test]
fn unsupported_missing_partial_read_only_and_bad_words_never_authorize() {
    let (access, _) = answering();
    assert!(access.release_word(AT).unwrap().is_none());
    let access = mapped();
    assert!(access.release_word(AT).unwrap().is_none(), "no mirror");
    let gate = access.releases.as_ref().unwrap();
    let rights = Protections::default();
    let denied = |at, section| {
        assert!(
            gate.prepare(at, &rights, || section, |_, _| unreachable!())
                .is_err()
        );
    };
    denied(AT, Some(view()));
    rights.set(AT, 3, Protections::WRITE).unwrap();
    denied(AT, Some(view()));
    rights.set(AT, MAP_PAGE, Protections::READ).unwrap();
    denied(AT, Some(view()));
    rights.set(AT, MAP_PAGE, Protections::WRITE).unwrap();
    denied(AT, None);
    denied(AT, Some(GuestSection { size: 3, ..view() }));
    denied(AT + 1, Some(view()));
    denied(u64::MAX - 3, Some(view()));
}

#[test]
fn revoke_then_restore_and_amm_unmap_then_remap_cancel_the_old_ticket() {
    let memory = mapped();
    let target = AtomicU32::new(7);
    for unmap in [false, true] {
        let publish = prepared(&memory, &target);
        // A real protocol request finishes on another thread while the ticket is held.
        // Reuse even the old serial to isolate the lifetime check from the identity check.
        std::thread::scope(|s| {
            s.spawn(|| {
                if unmap {
                    memory.unmap(AT, MAP_PAGE).unwrap();
                    memory
                        .protections
                        .set(AT, MAP_PAGE, Protections::WRITE)
                        .unwrap();
                } else {
                    memory.protect(AT, MAP_PAGE, Protections::READ).unwrap();
                    memory.protect(AT, MAP_PAGE, Protections::WRITE).unwrap();
                }
            });
        });
        assert!(publish(99).unwrap_err().to_string().contains("revoked"));
        assert_eq!(target.load(Ordering::Acquire), 7);
    }
    let publish = prepared(&memory, &target);
    memory.unmap(AT + MAP_PAGE, MAP_PAGE).unwrap();
    publish(99).unwrap();
    assert_eq!(target.load(Ordering::Acquire), 99);
}

#[test]
fn replacement_rights_loss_cancellation_and_failed_publication_are_terminal() {
    let memory = mapped();
    let gate = memory.releases.as_ref().unwrap();
    let target = AtomicU32::new(7);
    drop(prepared(&memory, &target));
    let current = Cell::new(view());
    let publish = gate
        .prepare(
            AT,
            &memory.protections,
            || Some(current.get()),
            |_, _| unreachable!(),
        )
        .unwrap();
    current.set(GuestSection {
        serial: 2,
        ..view()
    });
    assert!(publish(99).unwrap_err().to_string().contains("replaced"));
    let publish = prepared(&memory, &target);
    memory
        .protections
        .set(AT, MAP_PAGE, Protections::READ)
        .unwrap();
    assert!(publish(99).is_err());
    assert_eq!(target.load(Ordering::Acquire), 7);
    memory
        .protections
        .set(AT, MAP_PAGE, Protections::WRITE)
        .unwrap();
    let publish = gate
        .prepare(
            AT,
            &memory.protections,
            || Some(view()),
            |_, _| {
                assert!(
                    gate.0.try_lock().is_err(),
                    "changes excluded at publication"
                );
                Err(refused("release", AT, 4, "store failed"))
            },
        )
        .unwrap();
    assert!(
        publish(99)
            .unwrap_err()
            .to_string()
            .contains("store failed")
    );
    assert!(gate.lock().unwrap().0.is_empty());
}
