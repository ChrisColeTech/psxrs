//! Mapping guest memory outside an import call: libSceAmpr's AMM engine maps, unmaps and
//! protects ranges from its own thread, as the console's mapper does, so it needs the backend's
//! mappings without an `Args`. The AMM window is where those maps go.

use crate::RegistryError;

/// Where `sceAmprAmmGetVirtualAddressRanges` puts the AMM window, and its size: 512 GiB at
/// 8 TiB, the multimap range empty at its end. reference-matched: rps5e
/// `ps5hle/ampr/amm.rs` (`VA_BASE`, `VA_SIZE`) and `ampr/mod.rs:953-962`; AnyPS5 places 256 GiB
/// and a 32 GiB multimap range at the top of its arena. GTA VI reads back only the start
/// (docs/waves/GTA6.md, batch 5). Inside the PS5 span the lifted code accepts (W-ABI).
pub const AMM_BASE: u64 = 0x800_0000_0000;
pub const AMM_SIZE: u64 = 512 << 30;

/// Whether `[address, address + size)` lies in the AMM window.
pub fn in_amm_window(address: u64, size: u64) -> bool {
    address >= AMM_BASE && size <= AMM_SIZE && address - AMM_BASE <= AMM_SIZE - size
}

pub trait GuestMapper: Send + Sync {
    /// Commits `size` bytes at exactly `address` (zeroed), with the guest `protection` bits.
    fn map(&self, address: u64, size: u64, protection: u32) -> Result<(), RegistryError>;
    /// Takes `[address, address + size)` out of guest memory; pages not mapped are skipped.
    fn unmap(&self, address: u64, size: u64) -> Result<(), RegistryError>;
    /// Gives the mapped pages of the range the guest `protection` bits.
    fn protect(&self, address: u64, size: u64, protection: u32) -> Result<(), RegistryError>;
}
