//! A lender of two stages (`Lender::staged`, `docs/waves/BIND-FL.md`): each job's first stage
//! runs on the first thread and its second on the second, both in the order handed off; a
//! job's first stage runs while the job before it is in its second; a drain returns only once
//! every second stage has ended (so the memory is not touched past it); a failure in either
//! stage is answered at the drain and nothing after it reads.

use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;

use os::GuestAccess;

use super::super::Lender;
use super::{DRAW, LIMIT, Memory, handoff, published, refusal, sticky};
use crate::model::Error;

type Log = Arc<Mutex<Vec<(char, u8, String)>>>;

fn named() -> String {
    std::thread::current().name().unwrap_or("").to_owned()
}

fn read_pair(
    lender: &mut Lender,
    memory: &Memory,
    log: &Log,
    index: u8,
    after_first: impl FnOnce() + Send + 'static,
    before_second: impl FnOnce() + Send + 'static,
) {
    let (first_log, second_log) = (Arc::clone(log), Arc::clone(log));
    let first = move |memory: &dyn GuestAccess| {
        let mut byte = [0u8];
        memory.read(u64::from(index), &mut byte)?;
        first_log.lock().unwrap().push(('a', byte[0], named()));
        after_first();
        Ok(byte[0])
    };
    let second = move |memory: &dyn GuestAccess, byte: u8| {
        before_second();
        let mut again = [0u8];
        memory.read(u64::from(byte), &mut again)?;
        second_log.lock().unwrap().push(('b', again[0], named()));
        Ok(())
    };
    lender.lend_staged(memory, first, second).unwrap();
}

fn hold_second(lender: &mut Lender, memory: &Memory, log: &Log) -> mpsc::Sender<()> {
    let (entered, running) = mpsc::channel();
    let (release, gate) = mpsc::channel();
    let hold = move || {
        entered.send(()).unwrap();
        gate.recv_timeout(LIMIT).expect("release second zero");
    };
    read_pair(lender, memory, log, 0, || {}, hold);
    running.recv_timeout(LIMIT).expect("second zero entered");
    release
}

#[test]
fn both_stages_run_in_order_on_their_threads_and_overlap() {
    let (memory, log) = (Memory::default(), Log::default());
    let mut lender = Lender::staged("test-first", "test-second").unwrap();
    let release = hold_second(&mut lender, &memory, &log);
    let first_one = move || release.send(()).unwrap();
    read_pair(&mut lender, &memory, &log, 1, first_one, || {});
    for index in 2..6 {
        read_pair(&mut lender, &memory, &log, index, || {}, || {});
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
    // First one logged inside second zero's lifetime.
    let at = |wanted: (char, u8)| log.iter().position(|(s, i, _)| (*s, *i) == wanted);
    assert!(at(('a', 1)) < at(('b', 0)), "{log:?}");
    drop(lender);
    assert_eq!(memory.reads.load(Ordering::SeqCst), 12);
    assert_eq!(memory.late.load(Ordering::SeqCst), 0);
}

#[test]
fn a_failed_second_stage_is_answered_and_nothing_after_it_reads() {
    for held in [false, true] {
        failed_second(held);
    }
}

fn failed_second(held: bool) {
    let (memory, log) = (Memory::default(), Log::default());
    let mut lender = Lender::staged("test-first", "test-second").unwrap();
    let tail = published(&lender, 1, DRAW);
    let head = published(&lender, 0, DRAW);
    let (release, gate) = mpsc::channel();
    read_pair(&mut lender, &memory, &log, 0, || {}, || {});
    let first = |_: &dyn GuestAccess| Ok(());
    let refused = move |_: &dyn GuestAccess, ()| {
        if held {
            gate.recv_timeout(LIMIT).expect("release second");
        }
        Err(Error::Unsupported(DRAW.into()))
    };
    handoff(lender.lend_staged(&memory, first, refused), DRAW, held);
    let later = |lender: &mut Lender, index| {
        let (first_log, second_log) = (Arc::clone(&log), Arc::clone(&log));
        let first = move |_: &dyn GuestAccess| {
            first_log.lock().unwrap().push(('a', index, named()));
            Ok(())
        };
        let second = move |memory: &dyn GuestAccess, ()| {
            second_log.lock().unwrap().push(('b', index, named()));
            memory.read(0, &mut [0])?;
            Err(Error::Unsupported("later draw".into()))
        };
        lender.lend_staged(&memory, first, second)
    };
    if held {
        // Force a queued successor and a successful head wait before tail publication.
        later(&mut lender, 1).unwrap();
        lender.threads()[0].drain().unwrap();
        assert!(log.lock().unwrap().contains(&('a', 1, "test-first".into())));
        release.send(()).unwrap();
    }
    tail();
    sticky(&mut lender, DRAW);
    memory.gone.store(true, Ordering::SeqCst);
    // A healthy head may still accept work, but forwarding must now fail.
    handoff(later(&mut lender, 2), DRAW, false);
    head();
    refusal(later(&mut lender, 3).unwrap_err(), DRAW);
    sticky(&mut lender, DRAW);
    drop(lender);
    assert_eq!(memory.reads.load(Ordering::SeqCst), 2);
    assert_eq!(memory.late.load(Ordering::SeqCst), 0);
    let log = log.lock().unwrap();
    let seconds: Vec<u8> = log
        .iter()
        .filter(|(s, ..)| *s == 'b')
        .map(|it| it.1)
        .collect();
    assert_eq!(seconds, [0], "only the earlier second ran");
}

#[test]
fn a_failed_first_stage_is_answered_and_its_second_never_runs() {
    for held in [false, true] {
        failed_first(held);
    }
}

const LOOKS: &str = "no looks";

fn failed_first(held: bool) {
    let (memory, log) = (Memory::default(), Log::default());
    let mut lender = Lender::staged("test-first", "test-second").unwrap();
    let recorded = published(&lender, 0, LOOKS);
    let (release, gate) = mpsc::channel();
    let refused = move |_: &dyn GuestAccess| {
        if held {
            gate.recv_timeout(LIMIT).expect("release first");
        }
        Err::<(), _>(Error::Unsupported(LOOKS.into()))
    };
    let second_log = Arc::clone(&log);
    let second = move |_: &dyn GuestAccess, ()| {
        second_log.lock().unwrap().push(('b', 0, named()));
        Ok(())
    };
    handoff(lender.lend_staged(&memory, refused, second), LOOKS, held);
    let later = |memory: &dyn GuestAccess| {
        memory.read(0, &mut [0])?;
        Err(Error::Unsupported("later look".into()))
    };
    let queued = lender.lend_staged(&memory, later, |_, ()| Ok(()));
    handoff(queued, LOOKS, held);
    if held {
        release.send(()).unwrap();
    }
    recorded();
    sticky(&mut lender, LOOKS);
    memory.gone.store(true, Ordering::SeqCst);
    refusal(lender.lend(&memory, later).unwrap_err(), LOOKS);
    sticky(&mut lender, LOOKS);
    drop(lender);
    assert!(log.lock().unwrap().is_empty());
    assert_eq!(memory.reads.load(Ordering::SeqCst), 0);
    assert_eq!(memory.late.load(Ordering::SeqCst), 0);
}

#[test]
fn a_failed_first_still_drains_an_earlier_second_before_returning_memory() {
    let (memory, log) = (Memory::default(), Log::default());
    let mut lender = Lender::staged("test-first", "test-second").unwrap();
    let recorded = published(&lender, 0, LOOKS);
    let release = hold_second(&mut lender, &memory, &log);
    let first = |_: &dyn GuestAccess| Err(Error::Unsupported(LOOKS.into()));
    let result = lender.lend_staged(&memory, first, |_, ()| Ok(()));
    handoff(result, LOOKS, false);
    recorded();
    std::thread::scope(|scope| {
        let (start, started) = mpsc::channel();
        let (send, answer) = mpsc::channel();
        let (borrow, worker) = (&memory, &mut lender);
        scope.spawn(move || {
            start.send(()).unwrap();
            let result = worker.drain("a test");
            borrow.gone.store(true, Ordering::SeqCst);
            send.send(result).unwrap();
        });
        started.recv_timeout(LIMIT).unwrap();
        let pending = answer.recv_timeout(Duration::from_millis(100));
        release.send(()).unwrap();
        assert!(matches!(pending, Err(mpsc::RecvTimeoutError::Timeout)));
        refusal(answer.recv_timeout(LIMIT).unwrap().unwrap_err(), LOOKS);
    });
    sticky(&mut lender, LOOKS);
    lender.threads()[1].drain().unwrap();
    drop(lender);
    assert_eq!(memory.reads.load(Ordering::SeqCst), 2);
    assert_eq!(memory.late.load(Ordering::SeqCst), 0);
}
