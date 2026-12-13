//! Mac-only side channel. The session starts the pipe on the same thread that
//! drains commands. Only the socket workers (including timed releases) send.

use std::cell::RefCell;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::mpsc::{Receiver, Sender, SyncSender, sync_channel};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use crate::model::actions::Action;
use crate::model::control::{Command, Request};

#[path = "request_report.rs"]
mod report;
use report::{Budget, Report};

thread_local! {
    static UI: RefCell<Option<Arc<Trace>>> = const { RefCell::new(None) };
}

pub(super) fn start() -> Option<Arc<Trace>> {
    let trace = (std::env::var("PSXRS_DIAG_MAC_CAPTURE").as_deref() == Ok("1")).then(|| {
        let (trace, reports) = Trace::new();
        report::listen(reports);
        trace
    });
    UI.set(trace.clone());
    trace
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    Capture,
    Quit,
    Status,
    Other,
    Followup,
}

impl Kind {
    pub(super) fn of(command: &Command) -> Self {
        match command {
            Command::Capture(_) | Command::Action(Action::Capture(..)) => Self::Capture,
            Command::Quit => Self::Quit,
            Command::Status => Self::Status,
            _ => Self::Other,
        }
    }
}

// A single atomic publishes the dequeue number and phase together. Only the
// AppKit thread advances it. A timed-out command still has its place in FIFO.
const STRIDE: u64 = PHASES.len() as u64;
const PHASES: [&str; 8] = [
    "idle",
    "dispatch",
    "path",
    "host",
    "png",
    "publish_done",
    "feedback",
    "returned",
];

pub(in crate::services::platform) enum Stage {
    Dispatch = 1,
    Path,
    Host,
    Png,
    PublishDone,
    Feedback,
    Returned,
}

pub(super) struct Trace {
    sent: Mutex<u64>,
    current: AtomicU64,
    tick: AtomicU64,
    start: Instant,
    budget: Budget,
    reports: SyncSender<Report>,
}

impl Trace {
    pub(super) fn new() -> (Arc<Self>, Receiver<Report>) {
        let (reports, receiver) = sync_channel(128);
        let trace = Self {
            sent: Mutex::new(0),
            current: AtomicU64::new(0),
            tick: AtomicU64::new(0),
            start: Instant::now(),
            budget: Budget::default(),
            reports,
        };
        (Arc::new(trace), receiver)
    }

    fn now(&self) -> u64 {
        self.start.elapsed().as_micros() as u64
    }

    // Serialize only numbering and the unbounded send. No request metadata
    // queue, and neither the UI nor timeout reporting takes this mutex.
    pub(super) fn enqueue(
        &self,
        sender: &Sender<Request>,
        request: Request,
        kind: Kind,
    ) -> Result<u64, u64> {
        let mut sent = self
            .sent
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let id = *sent + 1;
        *sent = id;
        self.note(id, kind, "enqueue");
        if sender.send(request).is_err() {
            self.note(id, kind, "closed");
            return Err(id);
        }
        Ok(id)
    }

    fn mark(&self, id: u64, stage: Stage) {
        self.current.store(id * STRIDE + stage as u64, Relaxed);
    }
}

pub(in crate::services::platform) fn tick() {
    UI.with_borrow(|ui| {
        if let Some(trace) = ui {
            trace.tick.store(trace.now(), Relaxed);
        }
    });
}

pub(in crate::services::platform) fn stage(stage: Stage) {
    UI.with_borrow(|ui| {
        if let Some(trace) = ui {
            let current = trace.current.load(Relaxed);
            // Keyboard captures outside a socket dispatch have no request ID.
            if current != 0 && current % STRIDE != Stage::Returned as u64 {
                let id = current / STRIDE;
                trace.mark(id, stage);
                trace.note(id, Kind::Capture, "stage");
            }
        }
    });
}

pub(in crate::services::platform) fn dispatch(
    request: Request,
    run: impl FnOnce(Command) -> String,
) {
    let Some(trace) = UI.with_borrow(Clone::clone) else {
        let _ = request.reply.send(run(request.command));
        return;
    };
    let id = trace.current.load(Relaxed) / STRIDE + 1;
    let kind = Kind::of(&request.command);
    trace.mark(id, Stage::Dispatch);
    trace.note(id, kind, "dequeue");
    let reply = run(request.command);
    trace.mark(id, Stage::Returned);
    let failed = reply.starts_with("error:");
    let delivered = request.reply.send(reply).is_ok();
    // Synthetic releases intentionally have no receiver.
    if kind != Kind::Other {
        let event = match (delivered, failed) {
            (false, _) => "receiver_gone",
            (true, true) => "error_reply",
            (true, false) => "reply",
        };
        trace.note(id, kind, event);
    }
}

#[cfg(test)]
#[path = "request_tests.rs"]
mod tests;
