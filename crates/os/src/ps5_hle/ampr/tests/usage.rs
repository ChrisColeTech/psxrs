//! The engines' use is counted and taken once: submissions and their latency, reads, the waits
//! by engine, priority and what they waited for (most first), and the counter writes.

use std::time::{Duration, Instant};

use super::super::buffer::Command;
use super::{AprUse, Blocked, Waited, finished, of, read, submitted, waited, wrote};

fn blocked(priority: usize, on: Waited) -> Blocked {
    Blocked {
        engine: "ampr-apr",
        priority,
        on,
    }
}

#[test]
fn use_is_counted_and_taken_once() {
    AprUse::take();
    submitted();
    finished(Instant::now() - Duration::from_millis(3));
    read(
        (9, 0x2000, 4096),
        Duration::from_micros(250),
        Duration::from_micros(200),
    );
    read(
        (3, 0, 16),
        Duration::from_micros(50),
        Duration::from_micros(40),
    );
    waited(blocked(1, Waited::Counter(5)), Duration::from_micros(100));
    waited(blocked(2, Waited::Word(0x1000)), Duration::from_micros(700));
    waited(blocked(1, Waited::Counter(5)), Duration::from_micros(100));
    wrote("ampr-amm", 5);
    wrote("ampr-amm", 5);
    wrote("ampr-apr", 3);
    let used = AprUse::take();
    assert_eq!((used.submitted, used.finished, used.reads), (1, 1, 2));
    assert!(used.latency_us >= 3000 && used.latency_max_us == used.latency_us);
    assert_eq!((used.read_bytes, used.read_us), (4112, 300));
    assert_eq!(used.read_file_us, 240);
    let slowest = used.slowest.map(|it| (it.us, it.file, it.offset, it.size));
    assert_eq!(
        slowest,
        Some((250, 9, 0x2000, 4096)),
        "the slowest read is named"
    );
    assert_eq!(
        used.waits,
        vec![
            (blocked(2, Waited::Word(0x1000)), 700),
            (blocked(1, Waited::Counter(5)), 200)
        ]
    );
    assert_eq!(used.writes, vec![("ampr-apr", 3, 1), ("ampr-amm", 5, 2)]);
    assert_eq!(AprUse::take(), AprUse::default(), "taken once");
}

#[test]
fn only_a_wait_command_waits_for_something() {
    let wait = |counter| Command::Wait {
        source: 7,
        value: 1,
        compare: 0,
        counter,
    };
    assert_eq!(of(&wait(true)), Some(Waited::Counter(7)));
    assert_eq!(of(&wait(false)), Some(Waited::Word(7)));
    let write = Command::WriteCounter { index: 1, value: 2 };
    assert_eq!(of(&write), None);
}
