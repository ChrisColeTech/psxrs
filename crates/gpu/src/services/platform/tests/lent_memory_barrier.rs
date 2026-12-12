//! A job lent as a barrier (`Lender::lend_barrier`, ISSREF item 8b): it runs after every
//! second stage handed off before it and before every first stage handed off after it.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use os::GuestAccess;

use super::super::Lender;
use super::Memory;

type Log = Arc<Mutex<Vec<(char, u8)>>>;

fn hand_off(lender: &mut Lender, memory: &Memory, log: &Log, index: u8) {
    let (first_log, second_log) = (Arc::clone(log), Arc::clone(log));
    let first = move |_: &dyn GuestAccess| {
        first_log.lock().unwrap().push(('a', index));
        Ok(index)
    };
    let second = move |_: &dyn GuestAccess, index: u8| {
        std::thread::sleep(Duration::from_millis(15));
        second_log.lock().unwrap().push(('b', index));
        Ok(())
    };
    lender.lend_staged(memory, first, second).unwrap();
}

#[test]
fn a_barrier_runs_after_the_second_stages_before_it_and_before_the_first_stages_after() {
    let mut lender = Lender::staged("test-first", "test-second").unwrap();
    let (memory, log): (Memory, Log) = (Memory::default(), Arc::default());
    hand_off(&mut lender, &memory, &log, 0);
    hand_off(&mut lender, &memory, &log, 1);
    let barrier_log = Arc::clone(&log);
    let barrier = move |memory: &dyn GuestAccess| {
        let mut byte = [0u8];
        memory.read(9, &mut byte)?;
        barrier_log.lock().unwrap().push(('x', byte[0]));
        Ok(())
    };
    lender.lend_barrier(&memory, barrier).unwrap();
    hand_off(&mut lender, &memory, &log, 2);
    lender.drain("the test").unwrap();
    let log = log.lock().unwrap().clone();
    let at = |entry: (char, u8)| log.iter().position(|it| *it == entry).unwrap();
    let barrier = at(('x', 9));
    assert!(at(('b', 0)) < barrier && at(('b', 1)) < barrier, "{log:?}");
    assert!(barrier < at(('a', 2)), "{log:?}");
    assert_eq!(log.len(), 7);
}
