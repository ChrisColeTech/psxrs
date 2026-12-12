//! A lender of two stages (`Lender::staged`, `docs/waves/BIND-FL.md`): each job's first stage
//! runs on the first thread and its second on the second, both in the order handed off; a
//! job's first stage runs while the job before it is in its second; a drain returns only once
//! every second stage has ended (so the memory is not touched past it); a failure in either
//! stage is answered at the drain and nothing after it reads.

use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use os::GuestAccess;

use super::super::Lender;
use super::Memory;
use crate::model::Error;

type Log = Arc<Mutex<Vec<(char, u8, String)>>>;

fn named() -> String {
    std::thread::current().name().unwrap_or("").to_owned()
}

/// Hands off job `index`: its first stage reads byte `index` and logs it at once; its second
/// logs it after `slow`.
fn hand_off(lender: &mut Lender, memory: &Memory, log: &Log, index: u8, slow: Duration) {
    let (first_log, second_log) = (Arc::clone(log), Arc::clone(log));
    let first = move |memory: &dyn GuestAccess| {
        let mut byte = [0u8];
        memory.read(u64::from(index), &mut byte)?;
        first_log.lock().unwrap().push(('a', byte[0], named()));
        Ok(byte[0])
    };
    let second = move |memory: &dyn GuestAccess, byte: u8| {
        std::thread::sleep(slow);
        let mut again = [0u8];
        memory.read(u64::from(byte), &mut again)?;
        second_log.lock().unwrap().push(('b', again[0], named()));
        Ok(())
    };
    lender.lend_staged(memory, first, second).unwrap();
}

#[test]
fn both_stages_run_in_order_on_their_threads_and_overlap() {
    let mut lender = Lender::staged("test-first", "test-second").unwrap();
    let (memory, log) = (Memory::default(), Log::default());
    for index in 0..6 {
        hand_off(&mut lender, &memory, &log, index, Duration::from_millis(15));
    }
    lender.drain("a test").unwrap();
    memory.gone.store(true, Ordering::SeqCst);
    let log = log.lock().unwrap().clone();
    let stage = |kind: char| -> Vec<u8> {
        let of = log.iter().filter(|(stage, ..)| *stage == kind);
        of.map(|(_, index, _)| *index).collect()
    };
    assert_eq!(stage('a'), [0, 1, 2, 3, 4, 5]);
    assert_eq!(
        stage('b'),
        [0, 1, 2, 3, 4, 5],
        "every second stage ended by the drain"
    );
    assert!(log.iter().all(|(stage, _, thread)| match stage {
        'a' => thread == "test-first",
        _ => thread == "test-second",
    }));
    // The first stages ran ahead of the slow second ones: the second job's first stage ended
    // before the first job's second stage.
    let at = |wanted: (char, u8)| log.iter().position(|(s, i, _)| (*s, *i) == wanted);
    assert!(at(('a', 1)) < at(('b', 0)), "{log:?}");
    std::thread::sleep(Duration::from_millis(20));
    assert_eq!(memory.late.load(Ordering::SeqCst), 0);
}

#[test]
fn a_failed_second_stage_is_answered_and_nothing_after_it_reads() {
    let mut lender = Lender::staged("test-first", "test-second").unwrap();
    let (memory, log) = (Memory::default(), Log::default());
    hand_off(&mut lender, &memory, &log, 0, Duration::ZERO);
    let first = |_: &dyn GuestAccess| Ok(());
    let refused = |_: &dyn GuestAccess, ()| Err(Error::Unsupported("a refused draw".into()));
    lender.lend_staged(&memory, first, refused).unwrap();
    lender.drain("a test").expect_err("the refusal");
    // Refused at its hand-off, or in its first stage when the second refuses it: it never
    // reaches its second stage.
    for index in 1..3 {
        let (first_log, second_log) = (Arc::clone(&log), Arc::clone(&log));
        let first = move |_: &dyn GuestAccess| {
            first_log.lock().unwrap().push(('a', index, named()));
            Ok(())
        };
        let second = move |_: &dyn GuestAccess, ()| {
            second_log.lock().unwrap().push(('b', index, named()));
            Ok(())
        };
        let _ = lender.lend_staged(&memory, first, second);
    }
    for _ in 0..2 {
        let error = lender.drain("a test").expect_err("the refusal, again");
        assert!(error.to_string().contains("a refused draw"), "{error}");
    }
    let log = log.lock().unwrap();
    let seconds: Vec<u8> = log
        .iter()
        .filter(|(s, ..)| *s == 'b')
        .map(|it| it.1)
        .collect();
    assert_eq!(
        seconds,
        [0],
        "nothing after the refusal reached its second stage"
    );
}

#[test]
fn a_failed_first_stage_is_answered_and_its_second_never_runs() {
    let mut lender = Lender::staged("test-first", "test-second").unwrap();
    let (memory, log) = (Memory::default(), Log::default());
    let refused = |_: &dyn GuestAccess| Err::<(), _>(Error::Unsupported("no looks".into()));
    let second_log = Arc::clone(&log);
    let second = move |_: &dyn GuestAccess, ()| {
        second_log.lock().unwrap().push(('b', 0, named()));
        Ok(())
    };
    lender.lend_staged(&memory, refused, second).unwrap();
    let error = lender.drain("a test").expect_err("the refusal");
    assert!(error.to_string().contains("no looks"), "{error}");
    assert!(log.lock().unwrap().is_empty());
}
