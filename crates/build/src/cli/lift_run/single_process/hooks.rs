//! A cancelled hook must neither resume at the patched address nor execute
//! the original instruction. The runner halts on the third answer (`None`).

use super::{Arc, Devices, Manifest, Run};
use crate::cli::lift_run::frames_ahead::{self, Guest, Hook};
use crate::cli::lift_run::graphics::Graphics;
use crate::services::platform::{GuestHook, LiftImage};

impl Graphics {
    /// Publish registry stop first: only then can a clock-only main return a host stop.
    /// A close before installation runs this same callback immediately.
    pub(crate) fn stop_mac_on_close(&self, registry: &Arc<os::Registry>, image: LiftImage) {
        let Some(signal) = image.stop_signal() else {
            self.stop_registry_on_close(registry);
            return;
        };
        let registry = Arc::downgrade(registry);
        self.stop_on_close(Box::new(move || {
            if let Some(registry) = registry.upgrade() {
                registry.stop_lifecycle();
                signal();
            }
        }));
    }
}

pub(super) fn for_run(manifest: &Manifest, run: &Run, devices: &Devices) -> GuestHook {
    let main = manifest.runtime_modules.iter().find(|module| module.main);
    let base = main.map_or(0, |module| module.selected_base);
    let calls = Arc::clone(&run.access);
    let graphics = Arc::clone(&devices.graphics);
    let registry = Arc::clone(&run.registry);
    let guest = Guest {
        memory: run.access.clone(),
        call: Box::new(move |entry, arguments| {
            if registry.lifecycle_stopped() {
                return None;
            }
            calls.image.call_function(entry, &arguments)
        }),
        settle: Box::new(move || graphics.settled()),
        stopped: cancellation(&run.registry),
    };
    let hook = frames_ahead::install(&manifest.title_id, base, guest);
    cancellable(Arc::clone(&run.registry), hook)
}

fn cancellation(registry: &Arc<os::Registry>) -> Box<dyn Fn() -> bool + Send + Sync> {
    let registry = Arc::clone(registry);
    Box::new(move || registry.lifecycle_stopped())
}

fn cancellable(registry: Arc<os::Registry>, hook: Option<Hook>) -> GuestHook {
    Arc::new(move |id, gpr| {
        if registry.lifecycle_stopped() {
            return None;
        }
        let resume = hook.as_ref().is_some_and(|hook| hook(id, gpr));
        // Both label waits and nested calls can observe a stop during the hook.
        (!registry.lifecycle_stopped()).then_some(resume)
    })
}

#[cfg(test)]
#[path = "../tests/mac_hooks.rs"]
mod tests;
