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

/// The chain (ISSREF item 1): every Metal encoder of queue family `CHAIN_FAMILY`'s queue waits
/// for the one before it through one `MTLFence`, compute and blit (its patch `compute-queue`)
/// and, with `CHAIN_RENDER`, render (`chain-render`).
const CHAIN_FAMILY: &str = "MVK_TLG_CHAIN_QUEUE_FAMILY";
const CHAIN_RENDER: &str = "MVK_TLG_CHAIN_RENDER";

/// Whether the variables chain every encoder of `family`'s queue.
pub(super) fn chains(family: u32, chain_family: Option<&str>, render: Option<&str>) -> bool {
    chain_family.is_some_and(|it| it == family.to_string()) && render == Some("1")
}

/// Switches the patched behaviours on when the device is the patched build, its queue being
/// of `family`; answers whether its encoders are chained (then a submission need not wait for
/// the one before it on the device, `resources/command_chain.rs`).
pub(super) fn switch_on(instance: &Instance, physical: vk::PhysicalDevice, family: u32) -> bool {
    let (driver, info) = super::driver_settings::driver(instance, physical);
    if !is_patched(driver, &info) {
        return false;
    }
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        let mut on = Vec::new();
        let chain = [
            (CHAIN_FAMILY, family.to_string()),
            (CHAIN_RENDER, "1".into()),
        ];
        let switches = SWITCHES.map(|(name, value)| (name, value.to_owned()));
        for (name, value) in switches.into_iter().chain(chain) {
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
    let read = |name| std::env::var(name).ok();
    chains(
        family,
        read(CHAIN_FAMILY).as_deref(),
        read(CHAIN_RENDER).as_deref(),
    )
}

/// Apple's PCI vendor number: the GPUs whose tile a shader reads (programmable blending).
const APPLE: u32 = 0x106b;

/// Whether a pixel program may read its colour attachment at its own pixel as a subpass input
/// (ISSREF item 6): the patched build reads it from the tile on an Apple GPU (its patch
/// `framebuffer-fetch`), in draw order, with no copy and no end to the pass.
pub(super) fn reads_attachments(driver: vk::DriverId, info: &str, vendor: u32) -> bool {
    is_patched(driver, info) && vendor == APPLE
}

/// `reads_attachments` for the device.
pub(super) fn device_reads_attachments(instance: &Instance, physical: vk::PhysicalDevice) -> bool {
    let (driver, info) = super::driver_settings::driver(instance, physical);
    // SAFETY: physical belongs to instance.
    let vendor = unsafe { instance.get_physical_device_properties(physical) }.vendor_id;
    reads_attachments(driver, &info, vendor)
}

#[cfg(test)]
#[path = "tests/patched_driver.rs"]
mod tests;
