//! A guest for `lift_memory.rs`: its "guest memory" is `CELLS`, at guest address 0x1000. It
//! answers `BASE`, as the runner does, and no `READ` or `WRITE`. Main's calls are a semaphore's
//! creation (its handle is written into a cell), the unlock of the destroyed mutex a cell
//! names (read from it), and an unlock through a pointer at memory that does not exist.

use std::io::{BufRead, Write};
use std::sync::atomic::{AtomicU64, Ordering};

/// The semaphore's handle, then a mutex handle that says destroyed.
static CELLS: [AtomicU64; 2] = [AtomicU64::new(0), AtomicU64::new(2)];
const CELLS_AT: u64 = 0x1000;
const WINDOW: u64 = 0x100_0000_0000;
/// In the 64 KiB at the end of a process's address space, which Windows never maps.
const NEVER_MAPPED: u64 = 0x7fff_ffff_8000;

fn say(line: &str) {
    println!("{line}");
    std::io::stdout().flush().expect("flush");
}

fn call(request: u64, index: usize, arguments: [u64; 6]) {
    let integers: String = arguments.iter().map(|value| format!(" {value:x}")).collect();
    // the eight vector registers, the four stack words and the thread pointer
    let rest = " 0".repeat(13);
    say(&format!("REQ {request:x} 1 CALL {index} 140849e89{integers}{rest}"));
}

fn main() {
    let base = CELLS.as_ptr() as u64 - CELLS_AT;
    let missing = NEVER_MAPPED - base;
    assert!(missing < WINDOW, "this program is not near the end of the address space");
    call(1, 0, [CELLS_AT, 0x2000, 0, 0, 1, 0]);
    for line in std::io::stdin().lock().lines() {
        let line = line.expect("line");
        let words: Vec<&str> = line.split(' ').collect();
        match words.as_slice() {
            ["REQ", request, _, "BASE"] => say(&format!("RES {request} BASE {base:x}")),
            ["REQ", request, _, what, ..] => {
                eprintln!("the guest was asked to {what}");
                say(&format!("RES {request} ERROR"));
            }
            ["RES", "1", answer @ ..] => {
                let written = CELLS[0].load(Ordering::SeqCst) != 0;
                eprintln!("create: {answer:?}, handle written: {written}");
                call(2, 1, [CELLS_AT + 8, 0, 0, 0, 0, 0]);
            }
            ["RES", "2", answer @ ..] => {
                eprintln!("unlock a destroyed mutex: {answer:?}");
                call(3, 1, [missing, 0, 0, 0, 0, 0]);
            }
            _ => {}
        }
    }
}
