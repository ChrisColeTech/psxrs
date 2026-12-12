//! psxrs's own MoltenVK (`scripts/build/moltenvk_mac.sh`, docs/waves/ISSREF.md step M): the
//! patched behaviours it has are each read by the driver from an environment variable, so they
//! are switched on here, once, before the device is made, and only on a device that reports
//! that build (its `driverInfo` ends in `PATCHED_MARK`). The SDK's MoltenVK and every other
//! driver see nothing. A variable already set is left as it is, so a run can turn one off.

use std::sync::Once;

use ash::{Instance, vk};

/// The end of the patched build's `driverInfo` (its patch `psxrs-driver-info`).
const PATCHED_MARK: &str = " psxrs";

/// Each patched behaviour psxrs uses, and its value. `MVK_TLG_CONCURRENT_DISPATCH`: a
/// `vkCmdDispatch` encoder runs its dispatches concurrently, a pipeline barrier inside it
/// becoming a Metal memory barrier (ISSREF item 2, `wave_order.rs`).
pub(super) const SWITCHES: [(&str, &str); 1] = [("MVK_TLG_CONCURRENT_DISPATCH", "1")];

/// Whether `info`, a `driverInfo`, is the patched build's.
pub(super) fn is_patched(driver: vk::DriverId, info: &str) -> bool {
    driver == vk::DriverId::MOLTENVK && info.ends_with(PATCHED_MARK)
}

/// Switches the patched behaviours on when the device is the patched build.
pub(super) fn switch_on(instance: &Instance, physical: vk::PhysicalDevice) {
    let (driver, info) = super::driver_settings::driver(instance, physical);
    if !is_patched(driver, &info) {
        return;
    }
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        let mut on = Vec::new();
        for (name, value) in SWITCHES {
            if std::env::var_os(name).is_none() {
                // SAFETY: set once a process, before the device that reads it is made. Rust's
                // own readers of the environment take the same lock as this write; the driver
                // reads these names only after the device exists.
                unsafe { std::env::set_var(name, value) };
            }
            let now = std::env::var(name).unwrap_or_default();
            on.push(format!("{name}={now}"));
        }
        eprintln!("gpu: psxrs's MoltenVK ({info}): {}", on.join(", "));
    });
}

#[cfg(test)]
#[path = "tests/patched_driver.rs"]
mod tests;
