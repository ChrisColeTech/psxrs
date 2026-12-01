//! A guest for `lift_child_end.rs`. Like the runner's, its reader thread just returns when its
//! standard input ends, and main goes on. So it can outlive `lift-run`. It makes `guest-started`
//! in the package's folder, and ends by itself after `LIMIT`, so that a failing test leaves
//! nothing running for long.
//!
//! When the test makes `guest-end`, a thread ends the process with code 1. Main doesn't return
//! and nothing is written, so `lift-run` gets no word of it. Nobody else has to end it.

use std::io::BufRead;
use std::path::Path;
use std::time::Duration;

const LIMIT: Duration = Duration::from_secs(40);

fn main() {
    std::thread::spawn(|| std::io::stdin().lock().lines().for_each(drop));
    std::thread::spawn(|| {
        while !Path::new("guest-end").exists() {
            std::thread::sleep(Duration::from_millis(20));
        }
        std::process::exit(1);
    });
    std::fs::write("guest-started", "").expect("the sign that it started");
    std::thread::sleep(LIMIT);
}
