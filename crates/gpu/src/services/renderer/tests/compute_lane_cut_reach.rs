//! Inspect CPU selection only. A null handle marks the available group binding.

use ash::vk;
use shader::{DispatchMemory, DispatchSize};

use super::super::checks::validate;
use super::{GROUP, Memory, Walk, buffer, lane as lane_programs, others};
use crate::services::platform::LaneDispatch;
use crate::services::renderer::{compute_lane_cut as cut, compute_lane_for::lane_ranges};

#[allow(dead_code)]
#[path = "../../../../../shader/tests/support/cut_programs.rs"]
mod fixture;

#[test]
fn constant_load_after_last_barrier_respects_cut_threshold_and_alias_veto() {
    let mut words = fixture::CUT_WORDS.to_vec();
    // Give the second V# s[4:7], moving the workgroup index to s8.
    words[1] = 0x4a04_0008;
    words[22] = 0x7e0e_0208;
    words.splice(
        26..26,
        [
            0xe030_0008, // buffer_load_dword v8, off, s[4:7], 0 offset:8
            0x8001_0800,
            0xbf8c_0f70,
            0x4a0c_0d08, // v_add_i32 v6, vcc, v8, v6
        ],
    );
    let resources = fixture::CUT_RESOURCES + (4 << 1);
    let key = (77, GROUP, resources);
    let mut walk = Walk::default();
    let group = vk::Buffer::null();
    for (address, bytes) in [(0x8000, 12), (0x8000, 11), (0x1004, 11), (0x8000, 12)] {
        let user = [buffer(0x1000, 16384), buffer(address, bytes)].concat();
        let bin = lane_programs::binary(&words, user.clone(), resources, GROUP);
        let ready = walk.select(key, &bin, &Memory(Vec::new())).unwrap();
        assert_eq!(ready.variant.lengths[0].1, bytes / 4);
        let entry = walk.state.module(key, &ready.variant, &bin, false).unwrap();
        let module = &entry.shader;
        let fresh = shader::compile_lane(&ready.variant.binary(&bin)).unwrap();
        assert_eq!(module.words_to_validate(), fresh.words_to_validate());
        let halves = fresh.cut().unwrap();
        validate(module.words_to_validate());
        validate(&halves.first);
        validate(&halves.second);
        for count in [63, 64] {
            let groups = [count, 1, 1];
            let dispatch = DispatchMemory {
                first_group: [0; 3],
                size: DispatchSize::Groups(groups),
                user_data: &user,
                bindings: &ready.data.bindings,
                others: &others(),
            };
            let inputs = module.lane_inputs(&dispatch, &mut |_| None).unwrap();
            let ranges = lane_ranges(module, &inputs);
            let lane = LaneDispatch {
                key: ready.key,
                spirv: inputs.spirv,
                groups,
                ranges: &ranges,
                words: inputs
                    .resources
                    .words_binding
                    .map(|b| (b, &inputs.words[..])),
                gds: None,
                group: None,
            };
            let selected = cut::halves(lane, module, Some(group));
            if count == 63 || address == 0x1004 {
                assert_eq!(selected.len(), 1);
                assert_eq!(selected[0].key, ready.key);
                assert_eq!(selected[0].spirv, ready.spirv);
                assert!(selected[0].group.is_none());
            } else {
                assert_eq!(selected.len(), 2);
                assert_eq!(selected[0].spirv, halves.first);
                assert_eq!(selected[1].spirv, halves.second);
                assert_eq!(selected[0].key, ready.key ^ 0x6375_7431_0000_0000);
                assert_eq!(selected[1].key, ready.key ^ 0x6375_7432_0000_0000);
                for part in selected {
                    assert_eq!(part.group, Some((halves.binding, group)));
                    assert!(std::ptr::eq(part.ranges, ranges.as_slice()));
                }
            }
        }
    }
}
