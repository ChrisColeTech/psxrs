//! A title's hook from a guest thread (`words::HOOK`, `lift/runner_transport_c/hooks.rs`): its id
//! and sixteen registers come through the thread's import slot; the run's hook (`frames_ahead`)
//! runs here, on the slot's worker, and the registers go back with its answer. A guest function
//! the hook calls runs on the hooking thread, through the same slot (`SlotCallbacks`), as a
//! library's callback does during an import.

use std::cell::RefCell;
use std::sync::Arc;

use super::context::Callbacks;
use super::guest_access::Access;
use crate::cli::lift_run::families::Devices;
use crate::cli::lift_run::frames_ahead::{self, Guest, Hook};
use crate::constants::slots as words;
use crate::lift::Manifest;
use crate::services::platform::{SlotRequest, Slots};

thread_local! {
    /// The callbacks of the slot whose hook this worker is serving.
    static LINK: RefCell<Option<Arc<dyn Callbacks>>> = const { RefCell::new(None) };
}

/// The title's hooks for this run (none for a title without a patch, or with it off), over the
/// run's guest memory, the hooking thread's guest calls and the graphics queue.
pub(super) fn install(
    manifest: &Manifest,
    access: &Arc<Access>,
    devices: &Devices,
    slots: Arc<Slots>,
) -> Option<Hook> {
    let graphics = Arc::clone(&devices.graphics);
    let guest = Guest {
        memory: Arc::clone(access) as Arc<dyn os::GuestAccess>,
        call: Box::new(call),
        settle: Box::new(move || graphics.settled()),
        stopped: Box::new(move || slots.hooks_stopped()),
    };
    let main = manifest.runtime_modules.iter().find(|module| module.main);
    let base = main.map_or(0, |module| module.selected_base);
    frames_ahead::install(&manifest.title_id, base, guest)
}

/// The registers a hook's post carries in its vector words, two to a word, low first.
pub(super) fn registers(request: &SlotRequest) -> [u64; 16] {
    std::array::from_fn(|index| (request.xmm[index / 2] >> (64 * (index % 2))) as u64)
}

/// Serves slot `slot`'s hook with `hook` (none answers 0 and leaves the registers), its guest
/// calls through `link`, and answers it.
pub(super) fn answer(
    slots: &Slots,
    slot: usize,
    request: &SlotRequest,
    hook: Option<&Hook>,
    link: &Arc<dyn Callbacks>,
) {
    let mut gpr = registers(request);
    let id = request.integers[0] as u32;
    let answered = hook.is_some_and(|hook| {
        // A hook inside a guest function another hook called keeps the outer one's link.
        let outer = LINK.with(|held| held.replace(Some(Arc::clone(link))));
        let answered = hook(id, &mut gpr);
        LINK.with(|held| *held.borrow_mut() = outer);
        answered
    });
    // Neither resume nor fall through to guest code on cancellation. lx_hook halts
    // on a non-integer answer; the lifecycle check still decides whether DONE is clean.
    if slots.hooks_stopped() {
        slots.answer(slot, words::ERROR, 0);
    } else {
        slots.answer_hook(slot, &gpr, u64::from(answered));
    }
}

/// A hook's guest call, on the thread whose hook is being served; `None` outside a hook, or when
/// the function failed or halted.
fn call(entry: u64, arguments: [u64; 4]) -> Option<u64> {
    let link = LINK.with(|held| held.borrow().clone())?;
    link.function(entry, arguments).ok()
}

#[cfg(test)]
#[path = "tests/slot_hooks.rs"]
mod tests;
