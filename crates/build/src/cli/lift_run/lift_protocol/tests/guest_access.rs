use super::{WINDOW_SIZE, inside};

#[test]
fn only_ranges_inside_the_window_are_accessed() {
    assert!(inside("read", 0, 8).is_ok());
    assert!(inside("read", WINDOW_SIZE - 8, 8).is_ok());
    assert!(inside("read", WINDOW_SIZE - 7, 8).is_err());
    // base + this address would wrap to just below the window
    assert!(inside("write", u64::MAX - 0xf, 8).is_err());
    let error = inside("write", u64::MAX, 8).expect_err("wraps").to_string();
    assert!(error.contains("write") && error.contains("0xffffffffffffffff+0x8"));
}

/// An `Access` whose guest is a thread of the test: it answers every request `OK` and keeps
/// each request it was sent (`<thread> <command>`, in order). Its memory is this process's, and
/// it has no write-watch block, no mirror and no GPU hook until the test sets one.
#[cfg(windows)]
pub(in super::super) fn answering() -> (super::Access, Requests) {
    use std::io::{BufRead, BufReader, Write};

    let (from_host, to_guest) = std::io::pipe().expect("a pipe to the guest");
    let (to_host, mut replies) = std::io::pipe().expect("a pipe from the guest");
    let requests = Requests::default();
    let kept = std::sync::Arc::clone(&requests);
    std::thread::spawn(move || {
        for line in BufReader::new(from_host).lines().map_while(Result::ok) {
            let Some(rest) = line.strip_prefix("REQ ") else {
                continue;
            };
            let (request, asked) = rest.split_once(' ').unwrap_or((rest, ""));
            kept.lock().expect("requests").push(asked.to_owned());
            if writeln!(replies, "RES {request} OK").is_err() {
                return;
            }
        }
    });
    let (events, _) = std::sync::mpsc::channel();
    let channel = super::Channel::over(to_guest, to_host, events);
    let memory = crate::services::platform::ProcessMemory::this_process().expect("this process");
    let access = super::Access {
        releases: None,
        channel,
        memory,
        base: std::sync::OnceLock::new(),
        protections: os::Protections::default(),
        closed: 0..0,
        watch: super::write_watch::Tracker::default(),
        views: None,
        settle: std::sync::OnceLock::new(),
    };
    (access, requests)
}

/// The requests the test's guest was sent.
#[cfg(windows)]
pub(in super::super) type Requests = std::sync::Arc<std::sync::Mutex<Vec<String>>>;
