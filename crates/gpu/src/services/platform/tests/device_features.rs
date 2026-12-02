#![allow(clippy::expect_used)]

//! What the device's list of extensions says, with no device.

use std::ffi::CStr;

use ash::vk;

use super::{Supported, listed};

const RANGE: &CStr = c"VK_EXT_depth_range_unrestricted";
const CLAMP: &CStr = c"VK_EXT_depth_clamp_control";

fn extension(name: &CStr) -> vk::ExtensionProperties {
    let extension = vk::ExtensionProperties::default();
    extension.extension_name(name).expect("a short name")
}

#[test]
fn each_extension_is_found_only_by_its_own_name() {
    let others = [
        c"VK_EXT_depth_range_unrestricted_2",
        c"VK_EXT_depth_clamp_zero_one",
    ];
    for (names, wanted) in [
        (vec![], [false, false]),
        (others.to_vec(), [false, false]),
        (vec![others[0], RANGE], [true, false]),
        (vec![others[1], CLAMP], [false, true]),
        (vec![CLAMP, RANGE], [true, true]),
    ] {
        let list = names.iter().map(|name| extension(name)).collect();
        assert_eq!(listed(Ok(list)), (wanted, None), "{names:?}");
    }
}

/// Both are off, and the log gets one line with the error. Nothing fails, so a device is still
/// made, and a draw that needs one stops by name (`gfx10/tests/range.rs`).
#[test]
fn a_list_that_cannot_be_read_turns_both_off_with_one_line() {
    let error = vk::Result::ERROR_OUT_OF_HOST_MEMORY;
    let (on, line) = listed(Err(error));
    let line = line.expect("a line");
    assert_eq!(on, [false, false]);
    assert_eq!(line.lines().count(), 1);
    let code = error.as_raw().to_string();
    let names = [RANGE, CLAMP].map(|name| name.to_str().expect("a name"));
    for part in [names[0], names[1], "aren't used", &code] {
        assert!(line.contains(part), "{part}: {line}");
    }
}

/// Only what is supported is turned on.
#[test]
fn only_the_supported_extensions_are_turned_on() {
    for (range, clamp) in [(false, false), (true, false), (false, true), (true, true)] {
        let supported = Supported {
            anisotropic: false,
            rectangles: false,
            exact_samples: false,
            preserves_special_floats: false,
            unrestricted_depth_range: range,
            depth_clamp_control: clamp,
        };
        let expected = [(range, RANGE), (clamp, CLAMP)];
        let expected = expected.iter().filter(|(on, _)| *on).count();
        assert_eq!(supported.extensions().count(), expected);
    }
}
