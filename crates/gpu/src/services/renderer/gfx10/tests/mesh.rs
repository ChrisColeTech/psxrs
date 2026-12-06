#![allow(clippy::expect_used)]

//! Fast-launch draws (`mesh.rs`): GTA VI's `0x82030` is one, drawn as mesh workgroups unless
//! it is indexed; other launch modes are refused.

use os::{GuestAccess, RegistryError};

use super::super::mesh::fast_launch;
use super::super::reader::Reader;
use super::scene::words::context;
use crate::formats::gfx10::decode;
use crate::model::gfx10::DrawSource;
use crate::services::gfx10::State;

struct Nothing;

impl GuestAccess for Nothing {
    fn read(&self, address: u64, _: &mut [u8]) -> Result<(), RegistryError> {
        Err(RegistryError::new(
            "test",
            "memory",
            format!("{address:#x}"),
        ))
    }

    fn write(&self, _: u64, _: &[u8]) -> Result<(), RegistryError> {
        unreachable!("setting a register writes nothing")
    }
}

/// What `fast_launch` answers with `VGT_SHADER_STAGES_EN` set to `stages`.
fn launch(stages: u32, source: DrawSource) -> Result<bool, String> {
    let mut state = State::new().expect("a state");
    let words = context(0x2d5, &[stages]);
    let (command, _) = decode(&words, 0).expect("a packet");
    assert_eq!(state.apply(&command, &Nothing), Ok(true));
    fast_launch(Reader(&state), source).map_err(|error| error.to_string())
}

#[test]
fn gta_vi_s_stages_are_a_fast_launch_draw_unless_indexed() {
    let indexed = DrawSource::Indexed { first: 0 };
    assert_eq!(launch(0x0008_2030, DrawSource::Generated), Ok(true));
    let error = launch(0x0008_2030, indexed).expect_err("indexed");
    assert!(
        error.contains("an indexed fast-launch (mesh) draw"),
        "{error}"
    );
    assert!(error.contains("0x82030"), "{error}");
    // The pass-through stages launch as before, indexed or not.
    assert_eq!(launch(0x0200_2000, DrawSource::Generated), Ok(false));
    assert_eq!(launch(0x0200_2000, indexed), Ok(false));
    for mode in [2, 3] {
        let error = launch(0x2030 | mode << 19, DrawSource::Generated).expect_err("a mode");
        assert!(
            error.contains(&format!("fast launch mode {mode}")),
            "{error}"
        );
    }
}
