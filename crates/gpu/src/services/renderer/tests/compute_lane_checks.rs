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
