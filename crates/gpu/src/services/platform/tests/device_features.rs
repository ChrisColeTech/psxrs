#![allow(clippy::expect_used)]

//! What the device's list of extensions says, with no device.

use std::ffi::CStr;

use ash::vk;

use super::super::device_extensions::listed;
use super::super::extras::Extras;
use super::Supported;

const RANGE: &CStr = c"VK_EXT_depth_range_unrestricted";
const CLAMP: &CStr = c"VK_EXT_depth_clamp_control";
const ROBUST: &CStr = c"VK_EXT_robustness2";
const ALPHA: &CStr = c"VK_KHR_maintenance5";
const BARYCENTRIC: &CStr = c"VK_KHR_fragment_shader_barycentric";
const HOST: &CStr = c"VK_EXT_external_memory_host";
const MESH: &CStr = c"VK_EXT_mesh_shader";
const FEEDBACK: &CStr = c"VK_EXT_attachment_feedback_loop_layout";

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
        c"VK_KHR_maintenance4",
        c"VK_NV_fragment_shader_barycentric",
        c"VK_EXT_external_memory_dma_buf",
        c"VK_NV_mesh_shader",
        c"VK_EXT_attachment_feedback_loop_dynamic_state",
    ];
    let none = [false; 8];
    let only = |index: usize| std::array::from_fn(|at| at == index);
    for (names, wanted) in [
        (vec![], none),
        (others.to_vec(), none),
        (vec![others[0], RANGE], only(0)),
        (vec![others[1], CLAMP], only(1)),
        (
            vec![CLAMP, RANGE],
            [true, true, false, false, false, false, false, false],
        ),
        (vec![others[2], ROBUST], only(2)),
        (vec![others[3], ALPHA], only(3)),
        (vec![others[4], BARYCENTRIC], only(4)),
        (vec![others[5], HOST], only(5)),
        (vec![others[6], MESH], only(6)),
        (vec![others[7], FEEDBACK], only(7)),
        (
            vec![
                FEEDBACK,
                MESH,
                HOST,
                BARYCENTRIC,
                ALPHA,
                ROBUST,
                CLAMP,
                RANGE,
            ],
            [true; 8],
        ),
    ] {
        let list = names.iter().map(|name| extension(name)).collect();
        assert_eq!(listed(Ok(list)), (wanted, None), "{names:?}");
    }
}

/// All are off, and the log gets one line with the error. Nothing fails, so a device is still
/// made, and a draw that needs one stops by name (`gfx10/tests/range.rs`).
#[test]
fn a_list_that_cannot_be_read_turns_all_off_with_one_line() {
    let error = vk::Result::ERROR_OUT_OF_HOST_MEMORY;
    let (on, line) = listed(Err(error));
    let line = line.expect("a line");
    assert_eq!(on, [false; 8]);
    assert_eq!(line.lines().count(), 1);
    let code = error.as_raw().to_string();
    let names = [
        RANGE,
        CLAMP,
        ROBUST,
        ALPHA,
        BARYCENTRIC,
        HOST,
        MESH,
        FEEDBACK,
    ];
    let names = names.map(|name| name.to_str().expect("a name"));
    for part in names.into_iter().chain(["aren't used", &code]) {
        assert!(line.contains(part), "{part}: {line}");
    }
}

/// Only what is supported is turned on.
#[test]
fn only_the_supported_extensions_are_turned_on() {
    for bits in 0..256 {
        let [
            range,
            clamp,
            robust,
            alpha,
            barycentric,
            host,
            mesh,
            feedback,
        ] = [1, 2, 4, 8, 16, 32, 64, 128].map(|bit| bits & bit != 0);
        let limits = crate::services::platform::mesh::MeshLimits {
            counts: [1; 3],
            total: 1,
            shape: [1; 4],
        };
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
            independent_blend: alpha,
            dual_source_blend: alpha,
            alpha_targets: alpha,
            barycentric,
            guest_addresses: host,
            subgroups_of_32: robust,
            reductions: false,
            image_tables: false,
            mesh: mesh.then_some(limits),
            kept_tables: None,
            feedback_loop: feedback,
            extras: Extras {
                compute_derivatives: false,
                conservative_raster: false,
                push_most: 0,
            },
            doubles: barycentric,
            stores: [host, mesh],
        };
        let expected = [
            (range, RANGE),
            (clamp, CLAMP),
            (robust, ROBUST),
            (alpha, ALPHA),
            (barycentric, BARYCENTRIC),
            (host, HOST),
            (mesh, MESH),
            (feedback, FEEDBACK),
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
        // The two of `extras.rs` come last, each only when the device has it.
        let extras = Extras {
            compute_derivatives: true,
            conservative_raster: true,
            push_most: 0,
        };
        let both = Supported {
            extras,
            ..supported
        };
        // SAFETY: each pointer is a static, terminated name.
        let both: Vec<&CStr> = both
            .extensions()
            .map(|name| unsafe { CStr::from_ptr(name) })
            .collect();
        let last = [
            c"VK_KHR_compute_shader_derivatives",
            c"VK_EXT_conservative_rasterization",
        ];
        assert_eq!(both[expected.len()..], last);
        assert_eq!(supported.features().robust_buffer_access, u32::from(robust));
        let read = supported
            .features()
            .shader_storage_image_read_without_format;
        assert_eq!(
            read,
            u32::from(clamp),
            "a stored image's read is on only when supported"
        );
        let doubles = supported.features().shader_float64;
        assert_eq!(
            doubles,
            u32::from(barycentric),
            "doubles are on only when supported"
        );
        let features = supported.features();
        let stores = [
            features.fragment_stores_and_atomics,
            features.vertex_pipeline_stores_and_atomics,
        ];
        let expected = [u32::from(host), u32::from(mesh)];
        assert_eq!(stores, expected, "draw stages store only where supported");
    }
}
