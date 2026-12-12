//! Opt-in observations at the guest write boundary, serialized by the port lock.
//! A history prefix can have landed even if a later write fails: `batch` is the
//! number selected by drain, not a promise that the whole call succeeded.

use std::io::Write;
use std::time::{SystemTime, UNIX_EPOCH};

use super::data::DATA_BYTES;
use super::port::HANDLE;

const SECOND_US: u64 = 1_000_000;
const EDGES_PER_SECOND: usize = 32;
const MAX_LINES: usize = 4096;

#[derive(Default)]
pub(super) struct ReadTrace {
    history: Stream,
    state: Stream,
    lines: usize,
}

#[derive(Default)]
struct Stream {
    last: Option<([u8; 10], u8)>,
    second: u64,
    edges: usize,
    skipped: u64,
    calls: u64,
    writes: u64,
}

impl Stream {
    fn emit(&mut self, second: u64, controls: [u8; 10], connected: u8) -> bool {
        let key = (controls, connected);
        let changed = self.last.replace(key) != Some(key);
        if second != self.second {
            self.second = second;
            self.edges = 0;
        } else if !changed {
            return false;
        } else if self.edges >= EDGES_PER_SECOND {
            self.skipped += 1;
            return false;
        }
        self.edges += 1;
        true
    }
}

impl ReadTrace {
    pub(super) fn configured() -> Option<Box<Self>> {
        (std::env::var("PSXRS_DIAG_PAD_READS").as_deref() == Ok("1")).then(Box::default)
    }

    /// `requested` is absent for the single-state API. Count a poll on its first
    /// successful write. Repeated held samples count even with unchanged timestamps.
    pub(super) fn written(
        &mut self,
        requested: Option<usize>,
        index: usize,
        batch: usize,
        bytes: &[u8; DATA_BYTES],
    ) {
        if self.lines >= MAX_LINES {
            return;
        }
        let (api, stream) = match requested {
            Some(_) => ("scePadRead", &mut self.history),
            None => ("scePadReadState", &mut self.state),
        };
        let read = crate::startup_process_time::process_micros();
        let mut controls = [0; 10];
        controls.copy_from_slice(&bytes[..10]);
        let connected = bytes[76];
        stream.calls += u64::from(index == 0);
        stream.writes += 1;
        if !stream.emit(read / SECOND_US, controls, connected) {
            return;
        }
        let mut timestamp = [0; 8];
        timestamp.copy_from_slice(&bytes[80..88]);
        let sample = u64::from_le_bytes(timestamp);
        let unix_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis();
        let [a, b, c, d, lx, ly, rx, ry, l2, r2] = controls;
        let buttons = u32::from_le_bytes([a, b, c, d]);
        self.lines += 1;
        let _ = writeln!(
            std::io::stderr().lock(),
            "pad-read unix_ms={unix_ms} read_us={read} sample_us={sample} api={api} \
             handle={HANDLE} requested={} index={index} batch={batch} buttons={buttons:#x} \
             left={lx},{ly} right={rx},{ry} triggers={l2},{r2} connected={connected} \
             calls={} writes={} skipped={} limit={}",
            requested.unwrap_or(1),
            stream.calls,
            stream.writes,
            stream.skipped,
            self.lines == MAX_LINES,
        );
    }
}

#[test]
fn a_noisy_second_is_bounded_and_the_next_reports_the_held_state() {
    let mut stream = Stream::default();
    for i in 0..EDGES_PER_SECOND {
        assert!(stream.emit(0, [i as u8; 10], 1));
    }
    assert!(!stream.emit(0, [128; 10], 1));
    assert!(!stream.emit(0, [128; 10], 1));
    assert_eq!(stream.skipped, 1);
    assert!(stream.emit(1, [128; 10], 1));
    assert!(!stream.emit(1, [128; 10], 1));
    assert!(stream.emit(1, [128; 10], 0));
}
