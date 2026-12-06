//! The APR line: nothing when the engines did nothing; otherwise the counts, times, waits and
//! counter writes.

use super::line;

#[test]
fn the_line_names_the_counts_the_waits_and_the_writes() {
    assert_eq!(line(&os::AprUse::default()), "");
    let blocked = |priority, on| os::Blocked {
        engine: "ampr-apr",
        priority,
        on,
    };
    let used = os::AprUse {
        submitted: 3,
        finished: 2,
        latency_us: 5000,
        latency_max_us: 4000,
        reads: 2,
        read_bytes: 8192,
        read_us: 1500,
        waits: vec![
            (blocked(2, os::Waited::Word(0x1000)), 700),
            (blocked(1, os::Waited::Counter(5)), 200),
        ],
        writes: vec![("ampr-amm", 5, 2)],
    };
    assert_eq!(
        line(&used),
        "lift progress apr: 3 submitted, 2 finished (mean 2.50 ms, longest 4.00 ms); 2 reads, \
         8 KiB in 1.5 ms; blocked: apr p2 word 0x1000 0.7 ms, apr p1 counter 5 0.2 ms; \
         counters written: amm 5 x2\n"
    );
}
