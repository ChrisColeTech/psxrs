use super::*;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const CHILD: &str = "PSXRS_CPU_UNCERTAIN_CHILD";
const TEST: &str = concat!(
    "services::platform::resources::uncertain::tests::",
    "overlap_sync_failure_child"
);

struct Resource;
impl Drop for Resource {
    fn drop(&mut self) {
        eprintln!("UNSAFE_DROP");
    }
}

#[test]
fn overlap_sync_failure_child() {
    if std::env::var_os(CHILD).is_none() {
        return;
    }
    let _resource = Resource;
    let _ = synchronous(Err(Error::Driver("injected wait failure".into())), true);
    panic!("uncertain submission returned to resource owners");
}

#[test]
fn overlap_sync_failure_stops_before_temporary_owners_drop() {
    let mut child = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", TEST, "--nocapture"])
        .env(CHILD, "1")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let start = Instant::now();
    while child.try_wait().unwrap().is_none() {
        if start.elapsed() > Duration::from_secs(5) {
            child.kill().unwrap();
            child.wait().unwrap();
            panic!("CPU failure fixture exceeded five seconds");
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    let output = child.wait_with_output().unwrap();
    assert_eq!(output.status.code(), Some(words::FATAL_EXIT));
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(stderr.contains(words::FATAL));
    assert!(stderr.contains("injected wait failure"));
    assert!(!stderr.contains("UNSAFE_DROP"));
}

#[test]
fn overlap_unsubmitted_refusal_and_positive_completion_return_normally() {
    assert!(synchronous(Err(Error::Driver("recording refusal".into())), false).is_err());
    assert!(synchronous(Ok(()), false).is_ok());
}
