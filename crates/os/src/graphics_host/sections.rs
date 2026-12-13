//! Guest memory as the sections it lives in (docs/12 F3), for a device that maps and imports
//! them itself to read guest memory by address (docs/waves/RDNA.md batch 12). The device keeps
//! its own view of each section, so a view the guest drops stays valid until the device has
//! let go of it.

/// One host publication bound to a particular guest word. Dropping it cancels it.
/// Consume only after checked completion; an error is terminal, never a request to replay.
pub type ReleaseWord<'a> = Box<dyn FnOnce(u32) -> Result<(), crate::RegistryError> + 'a>;

/// One live view of guest memory: `size` bytes at guest `address`, from byte `offset` of its
/// section. `serial` tells a view from a later one at the same address.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GuestSection {
    pub address: u64,
    pub size: u64,
    pub offset: u64,
    pub serial: u64,
}

pub trait GuestSections: Send + Sync {
    /// Moves whenever a view is made or dies.
    fn generation(&self) -> u64;

    /// Every live view, in address order.
    fn live(&self) -> Vec<GuestSection>;

    /// A handle to `section`'s section in this process, which the caller closes; refused
    /// when the view is no longer live.
    fn open(&self, section: &GuestSection) -> Result<u64, String>;
}
