use super::*;
use front::model::FrontHost;
use std::sync::mpsc;
use std::time::{Duration, Instant};

#[test]
fn detach_is_not_completion_and_the_window_thread_never_waits_for_a_live_worker() {
    let dir = std::env::temp_dir().join(format!("run-close-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut host = RunHost::start(&dir, &dir, true, None).unwrap();
    let (release, wait) = mpsc::channel();
    host.thread = Some(std::thread::spawn(move || {
        wait.recv_timeout(Duration::from_secs(5)).unwrap();
    }));
    host.quit_requested();
    // No graphics: detachment is already complete, but the runtime has not logged its end.
    assert!(!host.close_ready().unwrap());
    release.send(()).unwrap();
    let start = Instant::now();
    while !host.close_ready().unwrap() {
        assert!(start.elapsed() < Duration::from_secs(5));
        std::thread::yield_now();
    }
    assert!(host.thread.is_none());
    assert!(host.close_ready().unwrap());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn completion_preserves_the_opening_and_a_write_failure_preserves_the_guest_error() {
    let file = std::env::temp_dir().join(format!("lift-close-{}.log", std::process::id()));
    for result in [Ok(()), Err("unavailable import".to_owned())] {
        std::fs::write(&file, "identity\n").unwrap();
        let expected = if result.is_ok() {
            play::ENDED
        } else {
            "psxrs-build: unavailable import"
        };
        finish_log(&file, result);
        assert_eq!(
            std::fs::read_to_string(&file).unwrap(),
            format!("identity\n{expected}\n")
        );
        std::fs::remove_file(&file).unwrap();
    }
    let state = finish_log(&file, Err("unavailable import".into()));
    assert!(state.contains("unavailable import"));
    assert!(state.contains(&*file.to_string_lossy()));
}
