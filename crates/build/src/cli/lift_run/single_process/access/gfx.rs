//! The gfx-tagged access's CPU address: a tagged address is the same pages as its low 40-bit
//! address, and only the guest's own committed, CPU-mapped ranges resolve (`os::gfx`). The
//! runner's resolver asks this on every out-of-window tagged access; a refusal stops the guest
//! with class 13, never by dereferencing the tag.

use super::Access;

impl Access {
    /// Whether the low 40-bit CPU address of `address` is committed and CPU-mapped for this
    /// access (a store asks for the write bit). The `Protections` record is the guest's own; a
    /// GPU-only range has no CPU bit and is refused. A range no HLE call recorded (the image,
    /// a stack) is accepted when the host pages are committed, which is the same CPU-accessible
    /// memory.
    ///
    /// The image asks with the low address it already took from the tag (`c_access.rs`
    /// `lx_range`); a tagged one is taken to its low address here too.
    pub(crate) fn resolve_gfx(&self, address: u64, size: u32, write: bool) -> bool {
        let low = os::gfx::low(address);
        let allowed = match self.protections.region(low) {
            Ok(Some((_, _, protection))) => protection & if write { 0x2 } else { 0x1 } != 0,
            Ok(None) => true,
            Err(_) => false,
        };
        allowed && self.is_mapped(low, u64::from(size))
    }
}
