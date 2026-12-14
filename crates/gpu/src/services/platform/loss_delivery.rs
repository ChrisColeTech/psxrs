//! A pending synchronous failure can exit before gpu-lost runs. Copy only scalar evidence:
//! no Done, probe, status query or lock acquisition that waits for another GPU user.

use super::super::{KEPT_BINDINGS, STATE};
use super::{Binding, PAIR, State, binding_text, ordered};
use std::fmt::Write as _;
use std::io::Write as _;

// At most 24 submission headers and 48 compressed rows across the entire retained queue.
pub(super) const MAX_BYTES: usize = 16 * 1024;

struct Batch {
    number: u64,
    queued: Option<u64>,
    buffer: u64,
    total: u64,
    rows: Vec<(Binding, u32)>,
}

pub(super) struct Tail {
    earlier: u64,
    batches: Vec<Batch>,
}

impl Tail {
    pub(super) fn copy(state: &State) -> Self {
        let mut left = KEPT_BINDINGS;
        let mut batches = Vec::with_capacity(state.sent.len());
        for it in ordered(state).into_iter().rev() {
            let bindings = &it.recording.bindings;
            let keep = left.min(bindings.len());
            left -= keep;
            batches.push(Batch {
                number: it.number,
                queued: it.queued,
                buffer: it.buffer,
                total: it.recording.total,
                rows: bindings.range(bindings.len() - keep..).copied().collect(),
            });
        }
        Self {
            earlier: state.numbered.saturating_sub(batches.len() as u64),
            batches,
        }
    }

    pub(super) fn write(&self, out: &mut String) {
        let mut rows = 0;
        let mut clipped = false;
        for batch in self.batches.iter().rev() {
            let queue = batch
                .queued
                .map_or_else(|| "unconfirmed".into(), |q| q.to_string());
            let shown: u64 = batch.rows.iter().map(|(_, n)| u64::from(*n)).sum();
            let truncated = shown != batch.total;
            clipped |= truncated;
            rows += batch.rows.len();
            let _ = writeln!(
                out,
                "  submission {}, queue {queue} buffer={:#x} shown={shown}/{} truncated={truncated}",
                batch.number, batch.buffer, batch.total
            );
            for (binding, times) in &batch.rows {
                let _ = writeln!(out, "    {} x{times}", binding_text(binding));
            }
        }
        if rows == 0 {
            out.push_str("  bindings unavailable no-retained-rows\n");
        }
        let _ = writeln!(
            out,
            "  rows={rows} truncated={clipped} earlier-submissions-unavailable={}",
            self.earlier
        );
    }
}

fn snapshot() -> String {
    let tail = match STATE.try_lock() {
        Ok(held) => held.as_ref().map(Tail::copy).ok_or("no-state"),
        Err(_) => Err("busy-or-poisoned"),
    };
    let mut out = String::from("loss emergency begin recorded-only completion=unknown\n");
    match tail {
        Ok(tail) => tail.write(&mut out),
        Err(reason) => {
            let _ = writeln!(out, "  bindings unavailable {reason}");
        }
    }
    if let Some(pair) = PAIR.get() {
        out.push_str(&pair());
    } else {
        out.push_str("  producer pair unavailable no-stream\n");
    }
    out.push_str("loss emergency end\n");
    out
}

pub(super) fn emit() {
    // Also report a loss before the first producer stream has attached.
    if std::env::var("PSXRS_DIAG_PRODUCERS").as_deref() != Ok("1") {
        return;
    }
    let text = snapshot();
    let bytes = if text.len() <= MAX_BYTES {
        text.as_bytes()
    } else {
        b"loss emergency begin\n  unavailable truncated=true byte-limit\nloss emergency end\n"
    };
    let _ = std::io::stderr().write_all(bytes);
}
