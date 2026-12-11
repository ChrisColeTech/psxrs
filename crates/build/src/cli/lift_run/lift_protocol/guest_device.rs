//! The device's side of the run's write watch (`os::watch::DeviceMemory`): what it wrote is
//! told to the tracker of the run's guest memory (`write_watch_device.rs`). The device imports
//! this process's views of guest memory, which the runner's arming never protects, so an import
//! needs nothing held.

use std::sync::{Arc, Mutex, PoisonError, Weak};

use super::guest_access::Access;

/// The run's guest memory, held weakly (the run owns it); a later run's replaces it.
static TOLD: Mutex<Weak<Access>> = Mutex::new(Weak::new());

struct Device;

impl os::watch::DeviceMemory for Device {
    fn wrote(&self, ranges: &[(u64, u64)]) {
        let told = TOLD
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .upgrade();
        if let Some(access) = told {
            access.watch.device_wrote(ranges);
        }
    }

    fn importing(&self, _pointer: usize, _bytes: u64, import: &mut dyn FnMut()) {
        import();
    }
}

/// From now on what the device writes is told to `access`'s tracker.
pub(super) fn tell(access: &Arc<Access>) {
    *TOLD.lock().unwrap_or_else(PoisonError::into_inner) = Arc::downgrade(access);
    // Registered once a process; a second run only replaces the memory it tells.
    let _ = os::watch::register_device_memory(Box::new(Device));
}
