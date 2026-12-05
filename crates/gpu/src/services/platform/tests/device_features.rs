#![allow(clippy::expect_used)]

//! What the device's list of extensions says, with no device.

use std::ffi::CStr;

use ash::vk;

use super::{Supported, listed};

const RANGE: &CStr = c"VK_EXT_depth_range_unrestricted";
const CLAMP: &CStr = c"VK_EXT_depth_clamp_control";
const ROBUST: &CStr = c"VK_EXT_robustness2";
const BARYCENTRIC: &CStr = c"VK_KHR_fragment_shader_barycentric";

fn extension(name: &CStr) -> vk::ExtensionProperties {
    let extension = vk::ExtensionProperties::default();
    extension.extension_name(name).expect("a short name")
}

#[test]
fn each_extension_is_found_only_by_its_own_name() {
    let others = [
        c"VK_EXT_depth_range_unrestricted_2",
        c"VK_EXT_depth_clamp_zero_one",
        c"VK_EXT_robustness",
        c"VK_NV_fragment_shader_barycentric",
    ];
    for (names, wanted) in [
        (vec![], [false, false, false, false]),
        (others.to_vec(), [false, false, false, false]),
        (vec![others[0], RANGE], [true, false, false, false]),
        (vec![others[1], CLAMP], [false, true, false, false]),
        (vec![CLAMP, RANGE], [true, true, false, false]),
        (vec![others[2], ROBUST], [false, false, true, false]),
        (vec![others[3], BARYCENTRIC], [false, false, false, true]),
        (
            vec![BARYCENTRIC, ROBUST, CLAMP, RANGE],
            [true, true, true, true],
        ),
    ] {
        let list = names.iter().map(|name| extension(name)).collect();
        assert_eq!(listed(Ok(list)), (wanted, None), "{names:?}");
    }
}

/// Both are off, and the log gets one line with the error. Nothing fails, so a device is still
/// made, and a draw that needs one stops by name (`gfx10/tests/range.rs`).
#[test]
fn a_list_that_cannot_be_read_turns_all_off_with_one_line() {
    let error = vk::Result::ERROR_OUT_OF_HOST_MEMORY;
    let (on, line) = listed(Err(error));
    let line = line.expect("a line");
    assert_eq!(on, [false; 4]);
    assert_eq!(line.lines().count(), 1);
    let code = error.as_raw().to_string();
    let names = [RANGE, CLAMP, ROBUST, BARYCENTRIC].map(|name| name.to_str().expect("a name"));
    for part in [names[0], names[1], names[2], names[3], "aren't used", &code] {
        assert!(line.contains(part), "{part}: {line}");
    }
}

/// Only what is supported is turned on.
#[test]
fn only_the_supported_extensions_are_turned_on() {
    for bits in 0..16 {
        let [range, clamp, robust, barycentric] = [1, 2, 4, 8].map(|bit| bits & bit != 0);
        let supported = Supported {
            anisotropic: false,
            rectangles: false,
            exact_samples: false,
            preserves_special_floats: false,
            unrestricted_depth_range: range,
            depth_clamp_control: clamp,
            robust_buffers: robust,
            storage_without_format: false,
            storage_read_without_format: clamp,
            barycentric,
        };
        let expected = [
            (range, RANGE),
            (clamp, CLAMP),
            (robust, ROBUST),
            (barycentric, BARYCENTRIC),
        ];
        let expected: Vec<&CStr> = expected
            .iter()
            .filter(|(on, _)| *on)
            .map(|it| it.1)
            .collect();
        let names: Vec<&CStr> = supported
            .extensions()
            // SAFETY: each pointer is one of `OPTIONAL`'s static, terminated names.
            .map(|name| unsafe { CStr::from_ptr(name) })
            .collect();
        assert_eq!(names, expected);
        assert_eq!(supported.features().robust_buffer_access, u32::from(robust));
        let read = supported
            .features()
            .shader_storage_image_read_without_format;
        assert_eq!(
            read,
            u32::from(clamp),
            "a stored image's read is on only when supported"
        );
    }
}
