#![allow(clippy::expect_used)]

//! Opt-in (`PSXRS_VULKAN=1`, the validation layer on): the selected device is made with the
//! extensions and features of `extras.rs` on, when it has them. The RTX 5090 has both
//! (`VK_KHR_compute_shader_derivatives` with the linear group mode, and conservative
//! rasterization overestimating by 1/512 pixel with degenerate triangles drawn).

use super::super::context::Context;

#[test]
fn a_device_that_has_them_is_made_with_them_on() {
    if std::env::var_os("PSXRS_VULKAN").is_none() {
        return;
    }
    let context = Context::create_selected().expect("a device");
    let extras = context.supported.extras;
    assert!(extras.compute_derivatives, "{extras:?}");
    assert!(extras.conservative_raster, "{extras:?}");
}
