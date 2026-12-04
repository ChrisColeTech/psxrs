use std::time::Duration;

use super::Called;

/// Functions and threads are named by how much they call, main and the job threads always,
/// with the host's time; a function without a name is its NID; a line starts from nothing.
#[test]
fn the_most_called_imports_are_named_once() {
    let mut called = Called::default();
    for (thread, library, nid, count, milliseconds) in [
        (3, "libkernel", "z-unnamed", 2, 10),
        (3, "libkernel", "a-unnamed", 2, 1),
        (70, "libSceVideoOut", "Up36PTk687E", 3, 100),
    ] {
        for _ in 0..count {
            called.add(thread, library, nid, Duration::from_millis(milliseconds));
        }
    }
    for thread in 100..110 {
        for nid in ["one", "two", "three", "four", "five", "six"] {
            called.add(thread, "libkernel", nid, Duration::ZERO);
        }
    }
    called.add(1, "libkernel", "main", Duration::from_millis(5));
    let line = called.take();
    let (line, main) = line.split_once("; main thread: ").unwrap_or_default();
    assert_eq!(main, "1 main (thread 1, 5 ms)");
    let start = "most: 3 sceVideoOutOpen (thread 70, 300 ms), 2 a-unnamed (thread 3, 2 ms), \
                 2 z-unnamed (thread 3, 20 ms), 1 main (thread 1, 5 ms), ";
    assert!(line.starts_with(start), "{line}");
    let (functions, threads) = line.split_once("; threads: ").unwrap_or_default();
    let longest = "; longest of the first threads: 2 z-unnamed (thread 3, 20 ms), \
                   1 main (thread 1, 5 ms), 2 a-unnamed (thread 3, 2 ms)";
    assert!(functions.ends_with(longest), "{functions}");
    assert!(threads.starts_with("100: 6 calls 0 ms, 101: 6 calls 0 ms, "));
    let last = "107: 6 calls 0 ms, 3: 4 calls 22 ms, 1: 1 calls 5 ms";
    assert!(threads.ends_with(last), "{threads}");
    let nothing = "most: ; longest of the first threads: ; threads: ; main thread: ";
    assert_eq!(called.take(), nothing);
}

/// Every main-thread import is named, most called first, however many the other threads make.
#[test]
fn every_main_thread_import_is_named() {
    let mut called = Called::default();
    for nid in ["a", "b", "c", "d", "e", "f", "g", "h", "i", "j"] {
        called.add(1, "libkernel", nid, Duration::from_millis(1));
    }
    called.add(1, "libkernel", "j", Duration::from_millis(1));
    for _ in 0..50 {
        called.add(9, "libkernel", "busy", Duration::ZERO);
    }
    let line = called.take();
    let (_, main) = line.split_once("; main thread: ").unwrap_or_default();
    let first = "2 j (thread 1, 2 ms), 1 a (thread 1, 1 ms), ";
    assert!(main.starts_with(first), "{main}");
    assert!(main.ends_with(", 1 i (thread 1, 1 ms)"), "{main}");
    assert_eq!(main.matches("(thread 1,").count(), 10, "{main}");
}
