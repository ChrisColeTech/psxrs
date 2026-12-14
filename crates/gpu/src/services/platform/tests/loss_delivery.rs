//! Child-only globals: no Vulkan device, no mutation of the parent test process.
use super::*;
use crate::constants::overlap::{FATAL, FATAL_EXIT};
use crate::constants::producer_trace::{CONSUMER, PRODUCER};
use crate::services::platform::context::vk_error;
use crate::services::platform::in_flight::report::loss_delivery_queue::in_child;
use crate::services::platform::producer_trace::{Binding, Lane, Placement, Recorder};
use std::io::{BufRead, BufReader, Read};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

// Private to resources. Compile the actual pending-owner exit here rather than
// widening its visibility or imitating its exit and ownership behavior.
#[allow(clippy::duplicate_mod)]
#[path = "../resources/uncertain.rs"]
mod uncertain;

const CHILD: &str = "PSXRS_CPU_LOSS_DELIVERY_CHILD";
static STARTED: OnceLock<std::sync::mpsc::SyncSender<()>> = OnceLock::new();

struct Owner;
impl Drop for Owner {
    fn drop(&mut self) {
        eprintln!("UNSAFE_DROP");
    }
}

fn delayed() {
    eprintln!("worker delayed");
    STARTED.get().unwrap().send(()).unwrap();
    loop {
        std::thread::park();
    }
}

fn record(recorder: &mut Recorder, run: u64, count: u64, program: u64) {
    for ordinal in 1..=count {
        let lane = Lane {
            run,
            ordinal,
            program,
            command: run,
            scratch: 123,
            retired: 0,
            key: 1,
            groups: [2, 1, 1],
        };
        let binding = Binding {
            index: 0,
            guest: 16,
            logical: 16,
            padded: None,
            stored: false,
            offset: 0,
            size: 16,
            place: Placement::Kept { filled: false },
        };
        recorder.record(lane, 1, std::iter::once(binding));
    }
}

fn archive() -> Box<Recorder> {
    let mut recorder = Recorder::enabled().unwrap();
    for run in [10, 20] {
        record(&mut recorder, run, 68, PRODUCER);
        recorder.seal(run, 68);
        record(&mut recorder, run + 1, 4, CONSUMER);
        recorder.seal(run + 1, 4);
    }
    recorder
}

#[test]
fn child() {
    let Ok(mode) = std::env::var(CHILD) else {
        return;
    };
    let lose = || vk_error("fence wait", ash::vk::Result::ERROR_DEVICE_LOST);
    in_child(mode == "busy", || {
        if mode == "normal" {
            let _recorder = archive();
            let _ = lose();
            let _ = lose();
            // The parent acknowledges the final ordinary row. No sleep or worker join.
            std::io::stdin().read_exact(&mut [0]).unwrap();
            return;
        }
        let _owner = Owner;
        let (tx, rx) = std::sync::mpsc::sync_channel(0);
        STARTED.set(tx).unwrap();
        PRODUCERS.set(delayed).unwrap();
        let mut recorder = (mode == "delayed" || mode == "busy").then(archive);
        if let Some(trace) = &mut recorder {
            record(trace, 22, 3, PRODUCER);
        }
        let _busy = (mode == "busy").then(|| ARCHIVE.get().unwrap().latest.try_lock().unwrap());
        let error = lose();
        rx.recv().unwrap();
        let _ = lose();
        let _ = uncertain::synchronous(Err(error), true);
        panic!("returned to pending owners");
    });
}

fn run(mode: &str, value: &str) -> String {
    let test = format!("{}::child", module_path!().split_once("::").unwrap().1);
    let mut child = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", &test, "--nocapture"])
        .env(CHILD, mode)
        .env(ENV, value)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    // A signature can exceed the pipe buffer. Drain concurrently even on a failing test.
    let pipe = child.stderr.take().unwrap();
    let mut input = child.stdin.take().unwrap();
    let normal = mode == "normal";
    let reader = std::thread::spawn(move || {
        let mut text = String::new();
        for line in BufReader::new(pipe).lines() {
            let line = line.unwrap();
            if normal
                && line.contains("pixel module 9dfb63dc903ad361")
                && text.contains("in flight at the loss:")
            {
                input.write_all(b"1").unwrap();
            }
            text.push_str(&line);
            text.push('\n');
        }
        text
    });
    let start = Instant::now();
    while child.try_wait().unwrap().is_none() {
        if start.elapsed() > Duration::from_secs(5) {
            child.kill().unwrap();
            child.wait().unwrap();
            panic!("loss child exceeded five seconds");
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    let text = reader.join().unwrap();
    if normal {
        assert!(child.wait().unwrap().success(), "{text}");
        return text;
    }
    assert_eq!(child.wait().unwrap().code(), Some(FATAL_EXIT), "{text}");
    assert!(
        text.contains("worker delayed") && text.contains(FATAL),
        "{text}"
    );
    assert!(text.contains("Vulkan fence wait failed with VkResult -4"));
    assert!(!text.contains("UNSAFE_DROP") && !text.contains("in flight at the loss:"));
    assert!(!text.contains("POLL_DONE") && !text.contains("producer lane "));
    text
}

#[test]
fn fatal_exit_can_beat_the_worker_but_not_the_emergency_summary() {
    let text = run("delayed", "1");
    assert_eq!(text.matches("loss emergency begin").count(), 1, "{text}");
    assert!(text.find("device lost at").unwrap() < text.find("loss emergency begin").unwrap());
    assert!(text.find("loss emergency end").unwrap() < text.find("worker delayed").unwrap());
    assert!(text.contains("rows=42 truncated=false"));
    assert!(text.contains("runs=20:21 age=stale uncertain=true"));
    assert!(text.contains("partial=3"));
    assert!(text.contains("count 504 instances 2 x1"));
}

#[test]
fn contended_state_does_not_wait_or_substitute_the_first_pair() {
    let text = run("busy", "1");
    assert!(text.contains("bindings unavailable busy-or-poisoned"));
    assert!(text.contains("producer pair unavailable busy-or-poisoned"));
    assert!(!text.contains("runs="));
    assert!(text.contains("loss emergency end"));
}

#[test]
fn before_stream_and_disabled_controls() {
    let text = run("early", "1");
    assert!(text.contains("producer pair unavailable no-stream"));
    assert!(text.contains("rows=42"));
    assert!(!run("disabled", "0").contains("loss emergency"));
}

#[test]
fn ordinary_report_still_prints_the_full_archive_and_polls_on_its_worker() {
    let text = run("normal", "1");
    assert_eq!(text.matches("loss emergency begin").count(), 1);
    assert!(text.contains("runs=20:21 age=tail uncertain=false"));
    assert_eq!(text.matches("producer lane ").count(), 72);
    assert_eq!(text.matches("in flight at the loss:").count(), 1);
    assert_eq!(text.matches("POLL_DONE").count(), 1);
    assert!(text.find("loss emergency end").unwrap() < text.find("producers loss latest").unwrap());
}
