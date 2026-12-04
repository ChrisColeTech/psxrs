//! The host side of the lift image's mutex protocol (`startup_mutex/image.rs`): the image's own
//! steps (compare-and-swap on the word, marking it host-managed) are done here by hand, between
//! the protocol calls, as the image would do them.

use super::*;
use crate::startup_mutex::image::{PROTOCOL, RETRY, SEAL};

const WORD: u64 = 0x60;
const HOST: u64 = 1 << 63;
const HANDLE: u64 = 0x8000;
const COND: u64 = 0x8008;
const DEADLOCK: u64 = 0x8002_000b;

fn word(fixture: &Fixture, address: u64, offset: u64) -> u64 {
    let args = ThreadArgs(0, &[], &fixture.2);
    crate::startup_attributes::read_pointer(&args, address + offset).unwrap()
}

fn set(fixture: &Fixture, address: u64, value: u64) {
    let args = ThreadArgs(0, &[], &fixture.2);
    args.write_memory(address + WORD, &value.to_le_bytes())
        .unwrap();
}

/// A protocol call (`PROTOCOL[call]`) by `thread`.
fn protocol(fixture: &Fixture, thread: u64, call: usize, args: &[u64]) -> u64 {
    let args = ThreadArgs(thread, args, &fixture.2);
    let call = Call {
        backend: Backend::Lift,
        thread,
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

/// An error-checking mutex at `HANDLE`: its object's address.
fn mutex(fixture: &Fixture) -> u64 {
    fixture.ok(1, MUTEX_INIT, &[HANDLE, 0]);
    word(fixture, HANDLE, 0)
}

#[test]
fn a_new_mutex_is_sealed_free_and_image_managed() {
    let fixture = Fixture::new();
    let address = mutex(&fixture);
    assert_eq!(word(&fixture, address, 0x68), SEAL ^ address);
    assert_eq!(
        word(&fixture, address, 0x70) & 0xffff_ffff,
        1,
        "error-checking"
    );
    assert_eq!(word(&fixture, address, WORD), 0);
    // Image-managed: every protocol call sends the image back to its fast path.
    for call in [0, 1, 2, 3] {
        assert_eq!(
            protocol(&fixture, 1, call, &[HANDLE, 0]),
            RETRY,
            "{}",
            PROTOCOL[call]
        );
    }
    // The console's own names never touch the word (the native backend's path).
    fixture.ok(1, LOCK, &[HANDLE]);
    fixture.ok(1, UNLOCK, &[HANDLE]);
    assert_eq!(word(&fixture, address, WORD), 0);
}

/// The image holds it twice (thread 5); thread 6 marks it host-managed and is refused, the host
/// now knowing the owner and depth; the owner's two unlocks go to the host, and the last gives
/// the mutex back to the image.
#[test]
fn the_host_adopts_the_images_owner_and_gives_the_mutex_back_when_idle() {
    let fixture = Fixture::new();
    let address = mutex(&fixture);
    set(&fixture, address, 5 | 2 << 32 | HOST);
    assert_eq!(protocol(&fixture, 6, 1, &[HANDLE]), BUSY);
    assert_eq!(word(&fixture, address, WORD), HOST, "adopted");
    assert_eq!(protocol(&fixture, 6, 3, &[HANDLE]), NOT_PERMITTED);
    assert_eq!(
        protocol(&fixture, 5, 0, &[HANDLE]),
        DEADLOCK,
        "error-checking relock"
    );
    assert_eq!(protocol(&fixture, 5, 3, &[HANDLE]), 0);
    assert_eq!(word(&fixture, address, WORD), HOST, "still held once");
    assert_eq!(protocol(&fixture, 5, 3, &[HANDLE]), 0);
    assert_eq!(
        word(&fixture, address, WORD),
        0,
        "free and idle: the image's again"
    );
    assert_eq!(protocol(&fixture, 5, 0, &[HANDLE]), RETRY);
}

/// A condition wait keeps the mutex the host's until its thread has it again, and a destroy is
/// refused while the image's owner holds it.
#[test]
fn condition_waits_and_destroys_go_through_the_host() {
    let fixture = Fixture::new();
    let address = mutex(&fixture);
    fixture.ok(1, COND_INIT, &[COND, 0]);
    set(&fixture, address, 7 | 1 << 32 | HOST);
    assert_eq!(protocol(&fixture, 7, 6, &[COND, HANDLE, 1_000]), TIMED_OUT);
    assert_eq!(
        word(&fixture, address, WORD),
        HOST,
        "held again by its waiter"
    );
    assert_eq!(
        protocol(&fixture, 7, 4, &[HANDLE]),
        BUSY,
        "destroy while held"
    );
    assert_eq!(protocol(&fixture, 7, 3, &[HANDLE]), 0);
    assert_eq!(word(&fixture, address, WORD), 0);
    set(&fixture, address, HOST);
    assert_eq!(protocol(&fixture, 7, 4, &[HANDLE]), 0);
    assert_eq!(word(&fixture, address, 0x68), 0, "no longer sealed");
    assert_eq!(word(&fixture, HANDLE, 0), 2, "the handle reads destroyed");
}

/// A thread that waits in the host keeps the mutex there: the owner's unlock does not give it
/// back while a waiter is counted, and the waiter's own unlock does.
#[test]
fn a_waiter_keeps_the_mutex_with_the_host() {
    let fixture = Fixture::new();
    let address = mutex(&fixture);
    set(&fixture, address, 8 | 1 << 32 | HOST);
    let waiter = fixture.start(move |fixture| protocol(fixture, 9, 0, &[HANDLE]));
    fixture.waits_for_the_mutex();
    assert_eq!(protocol(&fixture, 8, 3, &[HANDLE]), 0);
    assert_eq!(result(&waiter, "the waiter"), 0);
    assert_eq!(
        word(&fixture, address, WORD),
        HOST,
        "the waiter holds it in the host"
    );
    assert_eq!(protocol(&fixture, 9, 3, &[HANDLE]), 0);
    assert_eq!(word(&fixture, address, WORD), 0);
}
