//! The report of what was in flight at a device loss (`in_flight.rs`). Printed once, after the
//! device fault report. Only the optional non-polling tail can run here: the detached
//! report's fence checks may need locks held by the caller.

use std::fmt::Write;
use std::sync::atomic::{AtomicBool, Ordering};

use super::{Binding, State, Submission, Work, with};

#[path = "loss_delivery.rs"]
mod loss_delivery;
#[cfg(test)]
#[path = "tests/loss_delivery_queue.rs"]
pub(in crate::services::platform) mod loss_delivery_queue;

pub(in crate::services::platform) static REPORTED: AtomicBool = AtomicBool::new(false);
// Queue-only test crates have no wave stream. Only an opted-in stream installs a reporter.
pub(in crate::services::platform) static PRODUCERS: std::sync::OnceLock<fn()> =
    std::sync::OnceLock::new();
pub(in crate::services::platform) static PAIR: std::sync::OnceLock<fn() -> String> =
    std::sync::OnceLock::new();

impl State {
    pub(super) fn bind(&mut self, buffer: u64, mut binding: Binding) {
        // A pipeline handle may name a different pair by the time a loss is reported.
        if binding.work == Work::Draw {
            let pair = self
                .modules
                .get(&binding.pipeline)
                .copied()
                .unwrap_or_default();
            [binding.key, binding.program] = pair;
        }
        self.open.entry(buffer).or_default().add(binding);
    }
}

/// Prints the kept submissions once, the first time a loss is seen.
pub(in crate::services::platform) fn lost() {
    if REPORTED.swap(true, Ordering::SeqCst) {
        return;
    }
    loss_delivery::emit();
    let printed = std::thread::Builder::new()
        .name("gpu-lost".into())
        .spawn(|| {
            if let Some(report) = PRODUCERS.get() {
                report();
            }
            eprint!("{}", with(|state| text(state)));
        });
    if printed.is_err() {
        eprintln!("in flight at the loss: the report's thread could not be started");
    }
}

fn ordered(state: &State) -> Vec<&Submission> {
    let mut submissions: Vec<_> = state.sent.iter().collect();
    submissions.sort_by_key(|it| (it.queued.unwrap_or(u64::MAX), it.number));
    submissions
}

pub(super) fn text(state: &State) -> String {
    let mut out = format!(
        "in flight at the loss: the last {} submissions, in the queue's order, then those \
         without queue confirmation (ready includes failed waits; no completion proof)\n",
        state.sent.len()
    );
    if super::probe::enabled() {
        let missed = super::probe::MISSED.load(Ordering::Relaxed);
        let _ = writeln!(
            out,
            "  queue probe lock misses {missed}; missing events unknown; fence signals alone \
             do not prove submission acceptance"
        );
    }
    for submission in ordered(state) {
        submission_text(&mut out, submission);
    }
    out
}

fn submission_text(out: &mut String, submission: &Submission) {
    let Submission {
        number,
        queued,
        buffer,
        recording,
        done,
    } = submission;
    let readiness = match done {
        None => "snapshot only",
        Some(done) if done.is_done() => "ready or failed",
        Some(_) => "not observed ready",
    };
    let place = queued.map_or("queue unconfirmed".to_owned(), |it| format!("queue {it}"));
    let kept = recording.bindings.len();
    let _ = writeln!(
        out,
        "  submission {number}, {place} (command buffer {buffer:#x}): {readiness}, {} \
         bindings, the last {kept} distinct in a row:",
        recording.total
    );
    for (binding, times) in &recording.bindings {
        let _ = writeln!(out, "    {} x{times}", binding_text(binding));
    }
    recording.details(out);
}

fn binding_text(binding: &Binding) -> String {
    let Binding {
        work,
        pipeline,
        key,
        program,
        groups,
    } = binding;
    match work {
        Work::Draw => {
            let (vertex, pixel) = (key, program);
            let [count, instances, mesh] = groups;
            let what = if *mesh == 1 { "mesh draw" } else { "draw" };
            format!(
                "{what} pipeline {pipeline:#x} vertex module {vertex:016x} pixel module \
                 {pixel:016x} count {count} instances {instances}"
            )
        }
        _ => format!(
            "{} key {key:016x} program {program:016x} groups {groups:?} pipeline {pipeline:#x}",
            format!("{work:?}").to_lowercase()
        ),
    }
}
