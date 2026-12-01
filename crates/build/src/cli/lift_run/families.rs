//! The device families a run registers beside the kernel's: the pad, and (as they land) saves,
//! movies and synthesis. One place, so `lift-run` and the static import diff register the same
//! set.

use std::sync::Arc;

use os::{Registry, RegistryError};

/// Registers the families over `pad`, the pad the window's input writes. A run without a
/// window passes a pad nothing writes: the title then reads a pad that is not connected.
pub fn register(registry: &mut Registry, pad: Arc<os::PadInput>) -> Result<(), RegistryError> {
    os::register_pad(registry, pad)
}
