use super::{context::Context, device_order::Place};
use crate::model::Error;
use std::ffi::CStr;

impl Context {
    pub fn device_name(&self) -> Result<String, Error> {
        // SAFETY: Vulkan guarantees device_name is a nul-terminated fixed-size C string.
        let name = unsafe { CStr::from_ptr(self.properties.device_name.as_ptr()) };
        let Place { bus, device, .. } = self.place;
        name.to_str()
            .map(|name| format!("{name} at PCI bus {bus:02x}, device {device:02x}"))
            .map_err(|error| Error::Driver(format!("device name is not UTF-8: {error}")))
    }
}
