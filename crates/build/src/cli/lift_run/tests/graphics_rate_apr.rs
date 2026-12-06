//! The APR line: nothing when the engines did nothing; otherwise the counts, times, waits and
//! counter writes.

use super::line;

#[test]
fn the_line_names_the_counts_the_waits_and_the_writes() {
    assert_eq!(line(&os::AprUse::default(), &os::ReadOrder::default()), "");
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
        read_file_us: 1200,
        slowest: Some(os::SlowRead {
            us: 1100,
            file: 7,
            offset: 0x4000,
            size: 0x1000,
        }),
        amm: os::AmmTime {
            commands: 3,
            us: 2500,
            longest: Some((2000, "UnmapToPrt".to_owned())),
        },
        waits: vec![
            (blocked(2, os::Waited::Word(0x1000)), 700),
            (blocked(1, os::Waited::Counter(5)), 200),
        ],
        writes: vec![("ampr-amm", 5, 2)],
    };
    let none = os::ReadOrder::default();
    assert_eq!(
        line(&used, &none),
        "lift progress apr: 3 submitted, 2 finished (mean 2.50 ms, longest 4.00 ms); 2 reads, \
         8 KiB in 1.5 ms (1.2 ms in host files, slowest 1.10 ms (file 7 at 0x4000, 0x1000 \
         bytes)); blocked: apr p2 word 0x1000 0.7 ms, apr p1 counter 5 0.2 ms; \
         counters written: amm 5 x2; amm: 3 maps in 2.5 ms, longest 2.00 ms (UnmapToPrt)\n"
    );
    // With the reads' places and the lanes' runs.
    let order = os::ReadOrder {
        sequential: 1,
        near: 0,
        far: 1,
        runs: 1,
        run_reads: 2,
        run_us: 900,
    };
    let shown = line(&used, &order);
    assert!(
        shown.contains("0x1000 bytes); 1 sequential, 0 near, 1 far; 1 runs of 2 reads in 0.9 ms)")
    );
}
