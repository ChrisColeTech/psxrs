//! The host side of F6 (`startup_mutex/make.rs`, docs/waves/RUNTIME-LANE.md): the lift image keeps
//! every mutex's and condition's state in its guest object, so the host only makes the objects
//! (zeroed, sealed slots) and the static initializers' on first use, and destroys them.

use super::*;
use crate::startup_mutex::image::SEAL;
use crate::startup_mutex::make::{COND_SEAL, PROTOCOL};

const WORD: u64 = 0x60;
const MAGIC: u64 = 0x68;
const HANDLE: u64 = 0x8000;
const COND: u64 = 0x8008;
const STATIC: u64 = 0x8010;

fn word(fixture: &Fixture, address: u64, offset: u64) -> u64 {
    let args = ThreadArgs(0, &[], &fixture.2);
    crate::startup_attributes::read_pointer(&args, address + offset).unwrap()
}

fn set(fixture: &Fixture, address: u64, value: u64) {
    let args = ThreadArgs(0, &[], &fixture.2);
    args.write_memory(address, &value.to_le_bytes()).unwrap();
}

/// The image's call that makes a static object (`PROTOCOL[call]`) for the handle at `pointer`.
fn make(fixture: &Fixture, call: usize, pointer: u64) -> u64 {
    let args = ThreadArgs(1, &[pointer], &fixture.2);
    let call = Call {
        backend: Backend::Lift,
        thread: 1,
        module: crate::RUNTIME_LIBRARY,
        nid: PROTOCOL[call],
        caller: 0,
        args: &args,
    };
    match fixture.0.call(call).unwrap() {
        Value::Integer(value) => value,
        Value::Float(value) => panic!("{value}"),
    }
}

#[test]
fn a_new_mutex_is_a_sealed_free_slot_the_console_names_never_mark() {
    let fixture = Fixture::new();
    fixture.ok(1, MUTEX_INIT, &[HANDLE, 0]);
    let address = word(&fixture, HANDLE, 0);
    assert_eq!(word(&fixture, address, MAGIC), SEAL ^ address);
    let kind = word(&fixture, address, 0x70) & 0xffff_ffff;
    assert_eq!(kind, 1, "error-checking");
    assert_eq!(word(&fixture, address, WORD), 0);
    // os's own calls (a traced run, the native backend) keep their state on the host.
    fixture.ok(1, LOCK, &[HANDLE]);
    fixture.ok(1, UNLOCK, &[HANDLE]);
    assert_eq!(word(&fixture, address, WORD), 0);
}

/// inFAMOUS First Light's start-up (docs/waves/FAULT-FL.md, fault 1): a function that locks and
/// unlocks a mutex is called by a thread that holds it, and no answer is read. The console's
/// answers, which are these, end in EPERM for the outer unlock: the title's own, so it is
/// not counted among the refusals that are reported (32 lines at every start-up before). An
/// unlock no relock explains is still counted.
#[test]
fn the_unlock_a_refused_relock_leaves_over_is_the_titles_own() {
    const DEADLOCK: u64 = 0x8002_000b;
    let fixture = Fixture::new();
    fixture.ok(1, MUTEX_INIT, &[HANDLE, 0]);
    let unlock = |thread| fixture.call(thread, UNLOCK, &[HANDLE]).unwrap();
    let refusals = || fixture.1.refusals.load(Ordering::SeqCst);
    for _ in 0..40 {
        fixture.ok(18, LOCK, &[HANDLE]);
        assert_eq!(fixture.call(18, LOCK, &[HANDLE]).unwrap(), DEADLOCK);
        fixture.ok(18, UNLOCK, &[HANDLE]);
        // The mutex is free from here, as on the console: another thread takes it.
        fixture.ok(1, LOCK, &[HANDLE]);
        assert_eq!(unlock(18), NOT_PERMITTED, "the outer unlock");
        fixture.ok(1, UNLOCK, &[HANDLE]);
    }
    assert_eq!(refusals(), 0);
    // One more unlock than the relock left over, another thread's, and one after a trylock
    // (BUSY, which leaves none): each is reported.
    assert_eq!(unlock(18), NOT_PERMITTED);
    assert_eq!(unlock(7), NOT_PERMITTED);
    fixture.ok(18, LOCK, &[HANDLE]);
    assert_eq!(fixture.call(18, TRYLOCK, &[HANDLE]).unwrap(), BUSY);
    fixture.ok(18, UNLOCK, &[HANDLE]);
    assert_eq!(unlock(18), NOT_PERMITTED);
    assert_eq!(refusals(), 3);
}

#[test]
fn a_condition_is_a_sealed_slot_that_destroy_frees() {
    let fixture = Fixture::new();
    fixture.ok(1, COND_INIT, &[COND, 0]);
    let address = word(&fixture, COND, 0);
    assert_eq!(word(&fixture, address, MAGIC), COND_SEAL ^ address);
    assert_eq!(word(&fixture, address, WORD), 0);
    fixture.ok(1, COND_DESTROY, &[COND]);
    assert_eq!(word(&fixture, COND, 0), 1, "destroyed");
    assert_eq!(word(&fixture, address, MAGIC), 0, "unsealed");
    // The freed slot is the next object's, zeroed and sealed anew.
    fixture.ok(1, COND_INIT, &[COND, 0]);
    assert_eq!(word(&fixture, COND, 0), address);
    assert_eq!(word(&fixture, address, MAGIC), COND_SEAL ^ address);
}

#[test]
fn the_makes_give_a_static_initializer_its_object_once() {
    let fixture = Fixture::new();
    // A mutex's static initializer (0) becomes an error-checking mutex, made once.
    set(&fixture, STATIC, 0);
    let mutex = make(&fixture, 0, STATIC);
    assert!(mutex > 2);
    assert_eq!(word(&fixture, STATIC, 0), mutex);
    assert_eq!(word(&fixture, mutex, MAGIC), SEAL ^ mutex);
    assert_eq!(make(&fixture, 0, STATIC), mutex);
    // A destroyed handle (2) and a null pointer are no object.
    set(&fixture, STATIC, 2);
    assert_eq!(make(&fixture, 0, STATIC), 0);
    assert_eq!(make(&fixture, 0, 0), 0);
    // A condition's static initializer (0) likewise.
    set(&fixture, STATIC, 0);
    let condition = make(&fixture, 1, STATIC);
    assert!(condition > 2 && condition != mutex);
    assert_eq!(word(&fixture, condition, MAGIC), COND_SEAL ^ condition);
    assert_eq!(make(&fixture, 1, STATIC), condition);
}
