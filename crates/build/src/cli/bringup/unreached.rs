//! Stand-ins for the run-time services the graphics families register against. The
//! diff verb only enumerates the registered names; it never calls an import, so none of these
//! is ever reached, and each says so if it were.

use std::sync::Arc;

use os::{CommandBuffer, GraphicsEvent, GraphicsHost, GuestAccess, GuestMapper};
use os::{RegistryError, Surface};

struct Unreached;

fn unreached() -> RegistryError {
    RegistryError::new("bringup", "diff", "the diff verb calls no import")
}

impl GraphicsHost for Unreached {
    fn register_surface(&self, _: &Surface) -> Result<(), RegistryError> {
        Err(unreached())
    }

    fn present(&self, _: Option<&Surface>, _: &dyn GuestAccess) -> Result<(), RegistryError> {
        Err(unreached())
    }

    fn submit(
        &self,
        _: &[(CommandBuffer, CommandBuffer)],
        _: &dyn GuestAccess,
    ) -> Result<Vec<GraphicsEvent>, RegistryError> {
        Err(unreached())
    }

    fn execute(&self, _: &[u32], _: &dyn GuestAccess) -> Result<(), RegistryError> {
        Err(unreached())
    }

    fn frame_done(&self) -> Result<(), RegistryError> {
        Err(unreached())
    }
}

impl GuestAccess for Unreached {
    fn read(&self, _: u64, _: &mut [u8]) -> Result<(), RegistryError> {
        Err(unreached())
    }

    fn write(&self, _: u64, _: &[u8]) -> Result<(), RegistryError> {
        Err(unreached())
    }
}

impl GuestMapper for Unreached {
    fn map(&self, _: u64, _: u64, _: u32) -> Result<(), RegistryError> {
        Err(unreached())
    }

    fn unmap(&self, _: u64, _: u64) -> Result<(), RegistryError> {
        Err(unreached())
    }

    fn protect(&self, _: u64, _: u64, _: u32) -> Result<(), RegistryError> {
        Err(unreached())
    }
}

/// Guest memory and its mapper for the families that take them at registration (AMPR's
/// engines).
pub(super) fn memory() -> (Arc<dyn GuestAccess>, Arc<dyn GuestMapper>) {
    (Arc::new(Unreached), Arc::new(Unreached))
}

/// Registers the VideoOut, GnmDriver and AGC submit names.
pub(super) fn register(
    registry: &mut os::Registry,
    kernel: &os::KernelServices,
) -> Result<(), RegistryError> {
    let video = os::register_video_out(registry, kernel, Arc::new(Unreached), Arc::new(Unreached))?;
    let driver = os::register_gnm_driver(registry, kernel)?;
    os::register_gnm_submit(registry, &driver, &video, None)?;
    os::register_agc_submit(registry, &video, Arc::new(gpu::Gfx10Queue::new()))
}
