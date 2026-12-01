//! Changing what the guest's pages allow (`PROTECT`). The runner does it with real page
//! protection, so the guest's own writes, and the host's straight into its memory, are refused
//! by the system. An image linked before that request existed answers `ERROR`, which fails the
//! call by name.

use os::{Protections, RegistryError};

use super::channel::Channel;

pub(super) fn protect(
    (channel, thread): (&Channel, u64),
    kept: &Protections,
    (address, size): (u64, u64),
    protection: u32,
) -> Result<(), RegistryError> {
    let failed = |reason: String| {
        let detail = format!("{address:#x}+{size:#x} to {protection:#x}: {reason}");
        RegistryError::new("guest memory", "protect", detail)
    };
    // Guest code is lifted, not run from its pages, so they never need to be executable.
    let access = Protections::access(protection) & (Protections::READ | Protections::WRITE);
    let line = channel
        .transact(thread, &format!("PROTECT {address:x} {size:x} {access:x}"))
        .map_err(failed)?;
    if line != "OK" {
        return Err(failed(line));
    }
    kept.set(address, size, protection)
}
