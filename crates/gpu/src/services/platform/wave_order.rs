//! The order of a wave run's lane dispatches (docs/waves/FLWIN-REF.md, R1). A run holds one
//! guest stretch with no sync packet in it: the executor sends the open run before any packet
//! but a dispatch, a NOP or a register write (`executor/operation.rs`), and before an indirect
//! buffer. Nothing the guest issued orders two dispatches of one run, and the console's command
//! processor starts a dispatch's waves while the one before it still runs, so a lane dispatch
//! gets no barrier after it. What does order them keeps its barriers: the run's opening and
//! closing ones, a queued label's or copy's (`wave_queued.rs`), a scratch copy's
//! (`wave_lane_copies.rs`), and an image's transitions.
//!
//! **Diagnostic, never for play:** `PSXRS_DIAG_DISPATCH_BARRIERS=1` puts the barrier after
//! every lane dispatch back, as before R1, for a picture bisect.

use std::sync::OnceLock;

use ash::vk;

/// The switch that puts a barrier after every lane dispatch.
const SWITCH: &str = "PSXRS_DIAG_DISPATCH_BARRIERS";

/// Whether the switch's value asks for the barrier after every lane dispatch.
fn asks(value: Option<&str>) -> bool {
    value.is_some_and(|it| it.trim() == "1")
}

/// Whether each lane dispatch is followed by a barrier (the switch, read once).
fn after_each() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| asks(std::env::var(SWITCH).ok().as_deref()))
}

/// After a lane dispatch: nothing, unless the switch asks for the barrier.
pub(super) fn after_lane(device: &ash::Device, command: vk::CommandBuffer) {
    if after_each() {
        super::batch::between(device, command);
    }
}

#[cfg(test)]
#[path = "tests/wave_order.rs"]
mod tests;
