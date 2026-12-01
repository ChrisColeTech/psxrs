//! A guest for `lift_child_end.rs`. Like the runner's, its reader thread just returns when its
//! standard input ends, and main goes on. So it can outlive `lift-run`. It writes its process
//! ID to `guest-pid` in the package's folder, and ends by itself after `LIMIT`, so that
//! a failing test leaves nothing running for long.

use std::io::BufRead;
use std::time::Duration;

const LIMIT: Duration = Duration::from_secs(40);

fn main() {
    std::thread::spawn(|| std::io::stdin().lock().lines().for_each(drop));
    let id = std::process::id().to_string();
    // Written under another name first, so whoever waits for it never reads half of it.
    std::fs::write("guest-pid.part", id).expect("the process ID");
    std::fs::rename("guest-pid.part", "guest-pid").expect("the process ID's name");
    std::thread::sleep(LIMIT);
}
