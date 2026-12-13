//! Physical fence evidence only. A signal can belong to an empty replacement.
//! No reference back to the fence, command owner or device.

use super::{Attempt, Recording, State, Trace};
use ash::vk::{self, Handle};
use std::fmt::Write;
use std::sync::{Arc, OnceLock};

pub(in crate::services::platform) type Proof = Option<Arc<Generation>>;

pub(in crate::services::platform) struct Generation {
    handle: u64,
    serial: u64,
    observed: OnceLock<&'static str>,
}

impl Generation {
    pub(in crate::services::platform) fn new(handle: u64, serial: u64) -> Arc<Self> {
        Arc::new(Self {
            handle,
            serial,
            observed: OnceLock::new(),
        })
    }

    pub(in crate::services::platform) fn note(&self, serial: u64, event: &'static str) {
        if self.serial == serial {
            let _ = self.observed.set(event);
        }
    }

    pub(in crate::services::platform) fn result(&self) -> &'static str {
        self.observed.get().copied().unwrap_or("unobserved")
    }
}

impl Recording {
    pub(in crate::services::platform::in_flight) fn arm(&mut self, proof: Proof) {
        if proof.is_some() {
            self.trace().proof = proof;
        }
    }
}

impl Trace {
    pub(super) fn generation_text(&self, out: &mut String) {
        if let Some(g) = &self.proof {
            let _ = writeln!(
                out,
                "    fence {:#x}/{}: {}",
                g.handle,
                g.serial,
                g.result()
            );
        }
        if let Some(g) = &self.group {
            let _ = writeln!(
                out,
                "    group fence {:#x}/{}: {}",
                g.handle,
                g.serial,
                g.result()
            );
        }
        if let Some(result) = self.replacement {
            let _ = writeln!(
                out,
                "    empty replacement VkResult {result}; original not proved"
            );
        }
    }
}

impl State {
    /// The last main command owns a joined group's physical fence. A missing
    /// record is unknown, never a reason to substitute the previous generation.
    pub(super) fn group(&mut self, buffers: &[vk::CommandBuffer], attempt: Attempt) -> Proof {
        let last = buffers.last()?.as_raw();
        let trace = self.pending(last)?.probe.as_ref()?;
        trace
            .proof
            .as_ref()
            .filter(|g| g.handle == attempt.fence)
            .cloned()
    }

    fn replaced(&mut self, chain: (u64, u64, u64), fence: u64, result: i32) {
        for item in &mut self.sent {
            if let Some(trace) = &mut item.recording.probe
                && let Some(a) = trace.attempt
                && a.failure.is_some()
                && a.fence == fence
                && (a.timeline, a.before, a.after) == chain
                && item.queued.is_none()
            {
                trace.replacement = Some(result);
            }
        }
    }
}

pub(in crate::services::platform) fn replacement(
    (timeline, before, after): (vk::Semaphore, u64, u64),
    fence: vk::Fence,
    result: Result<(), vk::Result>,
) {
    let chain = (timeline.as_raw(), before, after);
    let code = result.err().unwrap_or(vk::Result::SUCCESS).as_raw();
    super::note(|state| state.replaced(chain, fence.as_raw(), code));
}

#[cfg(test)]
#[path = "tests/in_flight_generation.rs"]
mod tests;
