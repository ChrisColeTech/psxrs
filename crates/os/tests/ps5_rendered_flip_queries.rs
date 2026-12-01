#![allow(clippy::expect_used)]

//! The default of `GraphicsHost::present_rendered`. A host without its own can't tell whether
//! a PS5 display buffer was rendered, so its memory may be old.

use os::{CommandBuffer, GraphicsEvent, GraphicsHost, GuestAccess, RegistryError, Surface};

struct Plain;

impl GraphicsHost for Plain {
    fn register_surface(&self, _: &Surface) -> Result<(), RegistryError> {
        unreachable!("nothing is registered")
    }

    fn present(&self, _: Option<&Surface>, _: &dyn GuestAccess) -> Result<(), RegistryError> {
        unreachable!("memory may be old")
    }

    fn submit(
        &self,
        _: &[(CommandBuffer, CommandBuffer)],
        _: &dyn GuestAccess,
    ) -> Result<Vec<GraphicsEvent>, RegistryError> {
        unreachable!("nothing is submitted")
    }

    fn execute(&self, _: &[u32], _: &dyn GuestAccess) -> Result<(), RegistryError> {
        unreachable!("nothing is executed")
    }

    fn frame_done(&self) -> Result<(), RegistryError> {
        unreachable!("no frame ends")
    }
}

/// It stops by name. It must not answer "nothing was rendered", because the buffer's memory
/// would then be shown.
#[test]
fn a_host_that_cannot_tell_what_was_rendered_stops_by_name() {
    let surface = Surface {
        address: 0x8_8101_0000,
        width: 1920,
        height: 1080,
        pitch: 1920,
        pixel_format: 0x8000_0000,
        tiled: true,
    };
    let error = Plain.present_rendered(&surface).expect_err("unknown");
    assert_eq!(error.kind, "Unimplemented");
    assert!(error.detail.contains("0x881010000"), "{error}");
}
