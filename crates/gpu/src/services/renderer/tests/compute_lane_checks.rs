#![allow(clippy::unwrap_used, clippy::expect_used)]

use super::{LaneState, Source, TEXTURE, program, select};
use std::io::Write;
use std::process::{Command, Stdio};

pub(super) fn validate(words: &[u32]) {
    let tool = std::env::var_os("PSXRS_SPIRV_VAL").unwrap_or_else(|| {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        root.join("../../../RecompLauncherEngine/build/tools/vksdk-x/Bin/spirv-val.exe")
            .into_os_string()
    });
    let mut child = Command::new(tool)
        .args(["--target-env", "vulkan1.3", "-"])
        .stdin(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spirv-val");
    let bytes: Vec<_> = words.iter().flat_map(|word| word.to_le_bytes()).collect();
    child.stdin.take().unwrap().write_all(&bytes).unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success(), "{output:?}");
}

#[test]
fn truncated_descriptors_are_not_zero_filled_or_satisfied_by_a_cached_image() {
    for (source, length) in [(Source::S4, 11), (Source::Short, 7), (Source::Table, 31)] {
        let mut state = LaneState::default();
        let (valid, memory) = program(source, 9, TEXTURE);
        let expected = select(&mut state, &valid, &memory).unwrap();
        let (mut bad, mut missing) = program(source, 9, TEXTURE);
        match source {
            Source::Table => missing.0.truncate(length),
            _ => bad.registers.user_sgprs.truncate(length),
        }
        assert!(select(&mut state, &bad, &missing).is_err());
        assert_eq!(select(&mut state, &valid, &memory).unwrap(), expected);
    }
}

#[test]
fn short_reads_only_four_words_and_zero_extends() {
    let (mut binary, memory) = program(Source::Short, 8, TEXTURE);
    binary.registers.user_sgprs[8..12].fill(u32::MAX);
    let bound = select(&mut LaneState::default(), &binary, &memory).unwrap();
    assert_eq!(bound.descriptor[4..], [0; 4]);
}

#[test]
fn an_invalid_type_is_still_refused_after_a_success() {
    let (valid, memory) = program(Source::S4, 9, TEXTURE);
    let (invalid, _) = program(Source::S4, 14, TEXTURE);
    let mut state = LaneState::default();
    let before = select(&mut state, &valid, &memory).unwrap();
    let fresh = select(&mut LaneState::default(), &invalid, &memory).unwrap_err();
    assert!(fresh.contains("type 14"), "{fresh}");
    for _ in 0..2 {
        assert_eq!(select(&mut state, &invalid, &memory).unwrap_err(), fresh);
    }
    assert_eq!(select(&mut state, &valid, &memory).unwrap(), before);
}

#[test]
fn one_coordinate_can_recover_after_planning_and_a_plane_are_refused() {
    let (mut line, memory) = program(Source::S4, 8, TEXTURE);
    let (mut plane, _) = program(Source::S4, 9, TEXTURE);
    // Remove the instruction defining the second coordinate.
    line.code.drain(4..8);
    plane.code.drain(4..8);
    let fresh = select(&mut LaneState::default(), &line, &memory).unwrap();
    validate(&fresh.spirv);
    let mut state = LaneState::default();
    assert!(select(&mut state, &plane, &memory).is_err());
    assert_eq!(select(&mut state, &line, &memory).unwrap(), fresh);
}

#[test]
fn an_unresolved_image_after_a_failed_plan_must_not_share_untyped_results() {
    // Reaching definitions stop after 16 moves; the lane translator can
    // still follow the unchanged register directly. Only a line has enough
    // coordinates, so no successful 2D plan can supply the missing path.
    let make = |kind| {
        let (mut binary, _) = program(Source::S4, kind, TEXTURE);
        binary.code.drain(4..8);
        let mov = 0xbe84_0304u32.to_le_bytes(); // s_mov_b32 s4, s4
        binary.code.splice(..0, mov.repeat(17));
        binary
    };
    let (line, plane) = (make(8), make(9));
    let reads = shader::dispatch_reads(&line, super::RESOURCES).unwrap();
    let image = |r: &shader::DescriptorRead| matches!(r.kind, shader::DescriptorKind::Image { .. });
    assert!(reads.iter().filter(|r| image(r)).any(|r| r.path.is_none()));
    let unassumed = super::super::LaneFor::default().unassumed();
    assert!(shader::compile_lane(&unassumed.binary(&line)).is_ok());
    assert!(shader::compile_lane(&unassumed.binary(&plane)).is_err());
    let memory = super::Memory(Vec::new());
    for order in [[&line, &plane], [&plane, &line]] {
        let mut state = LaneState::default();
        for binary in order {
            let error = select(&mut state, binary, &memory).unwrap_err();
            assert_eq!(error, "unresolved lane image paths");
        }
        assert_eq!(state.modules.len(), 1, "cache only the failed plan");
    }
}

#[test]
fn discovery_error_does_not_enable_an_untyped_retry() {
    let (mut binary, memory) = program(Source::S0, 9, TEXTURE);
    binary.code = super::images::LOAD[0].to_le_bytes().to_vec(); // missing second word
    assert!(shader::dispatch_reads(&binary, super::RESOURCES).is_err());
    let mut state = LaneState::default();
    let error = select(&mut state, &binary, &memory).unwrap_err();
    assert_eq!(error, "unresolved lane image paths");
    assert_eq!(state.modules.len(), 1);
}

#[test]
fn repeated_failed_variants_leave_both_valid_entries_usable() {
    for source in [Source::S0, Source::S4, Source::Table] {
        let mut state = LaneState::default();
        for kind in [9, 8, 9, 14, 14, 8, 9] {
            let (binary, memory) = program(source, kind, TEXTURE);
            let result = select(&mut state, &binary, &memory);
            if kind == 14 {
                assert!(result.unwrap_err().contains("type 14"));
            } else {
                assert_eq!(result.unwrap().descriptor[3] >> 28, kind);
            }
        }
        assert_eq!(state.modules.len(), 4);
        assert_eq!(state.modules.values().filter(|m| m.is_err()).count(), 1);
    }
}

#[test]
fn proof_observes_real_typed_lookups_and_does_not_count_the_plan_as_a_dispatch() {
    use super::super::trace::Proof;

    for (source, register) in [(Source::S0, 0), (Source::S4, 4)] {
        let proof = Proof::parse("ac").unwrap();
        let mut state = LaneState::default();
        for kind in [9, 8, 9, 14, 14] {
            let (binary, memory) = program(source, kind, TEXTURE);
            let fresh = select(&mut LaneState::default(), &binary, &memory);
            let _scope = proof.begin(0xac).unwrap();
            let result = select(&mut state, &binary, &memory);
            assert_eq!(result, fresh);
            if kind == 14 {
                state.tell(0xac, &result.unwrap_err());
            }
        }
        // CPU selection stops before recording: no runner-local hits or recorded successes.
        let text = proof.summary();
        assert!(text.contains("dropped=0 rows=3"), "{text}");
        for (kind, shape) in [(9, "Plane"), (8, "Line")] {
            let direct = format!("direct: Some([({register}, Some({kind}))])");
            let line = text.lines().find(|s| s.contains(&direct)).unwrap();
            assert!(line.contains(&format!("compiled: [(1, {shape}, Some({kind}))]")));
            assert!(line.contains("variant: Some") && line.contains("local: 0"));
        }
        let failed = text.lines().find(|l| l.contains("Refused")).unwrap();
        assert!(failed.contains("count=2 ") && failed.contains("Some(14)"));
        assert!(failed.contains("variant: None") && failed.contains("compiled: []"));
        assert!(!text.contains("Recorded"));
        assert_eq!(state.modules.len(), 4);
    }
}
