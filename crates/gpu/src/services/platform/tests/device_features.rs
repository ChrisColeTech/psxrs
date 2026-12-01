#![allow(clippy::expect_used)]

//! What the device's list of extensions says, with no device.

use std::ffi::CStr;

use ash::vk;

use super::unrestricted_depth_range;

fn extension(name: &CStr) -> vk::ExtensionProperties {
    let extension = vk::ExtensionProperties::default();
    extension.extension_name(name).expect("a short name")
}

#[test]
fn only_a_list_with_the_extension_turns_it_on() {
    let other = extension(c"VK_EXT_depth_range_unrestricted_2");
    let wanted = extension(c"VK_EXT_depth_range_unrestricted");
    assert_eq!(unrestricted_depth_range(Ok(Vec::new())), (false, None));
    assert_eq!(unrestricted_depth_range(Ok(vec![other])), (false, None));
    let both = unrestricted_depth_range(Ok(vec![other, wanted]));
    assert_eq!(both, (true, None));
}

/// It is off, and the log gets one line with the error. Nothing fails, so a device is still
/// made, and a draw that needs the extension stops by name (`gfx10/tests/range.rs`).
#[test]
fn a_list_that_cannot_be_read_turns_it_off_with_one_line() {
    let error = vk::Result::ERROR_OUT_OF_HOST_MEMORY;
    let (on, line) = unrestricted_depth_range(Err(error));
    let line = line.expect("a line");
    assert!(!on);
    assert_eq!(line.lines().count(), 1);
    let code = error.as_raw().to_string();
    for part in ["VK_EXT_depth_range_unrestricted isn't used", &code] {
        assert!(line.contains(part), "{part}: {line}");
    }
}
