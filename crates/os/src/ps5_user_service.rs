//! `libSceUserService` per-user settings only PS5 titles import: the accessibility getters, the
//! age level and the game presets. Each getter takes `(user id, int32 *out)`; the output pointer
//! is checked before the user (INVALID_ARGUMENT `0x80960005`), a user that is not the one
//! signed-in local user is NOT_LOGGED_IN (`0x80960009`).
//!
//! Values (reference-matched: rps5e `ps5hle/user_service.rs:209-234,361-368`): chat
//! transcription, press-and-hold delay, zoom and zoom-follows-focus are off (0); trigger effect
//! and vibration are on (1); the age level is 9.
//!
//! `sceUserServiceGetGamePresets(user, SceUserServiceGamePresets *)`: the structure starts with
//! its own size as a u64; the caller's size (0 or larger than 40 = 40, at least 8) is cleared and
//! the first field set to the full 40 bytes: no preset is chosen. reference-matched: rps5e
//! `user_service.rs:64-65,184-207`.

use std::sync::Arc;

use crate::{Args, Registry, RegistryError, Value};

const LIBRARY: &str = "libSceUserService";
const INVALID_ARGUMENT: u64 = 0x8096_0005;
const NOT_LOGGED_IN: u64 = 0x8096_0009;
/// The one local user (`startup_user_service.rs`).
const INITIAL_USER_ID: u32 = 0x1000_0000;
const GAME_PRESETS_SIZE: usize = 40;
const AGE_LEVEL: i32 = 9;

/// (NID, name, value written).
const SETTINGS: &[(&str, &str, i32)] = &[
    (
        "rnEhHqG-4xo",
        "sceUserServiceGetAccessibilityChatTranscription",
        0,
    ),
    (
        "ZKJtxdgvzwg",
        "sceUserServiceGetAccessibilityPressAndHoldDelay",
        0,
    ),
    (
        "-3Y5GO+-i78",
        "sceUserServiceGetAccessibilityTriggerEffect",
        1,
    ),
    ("qWYHOFwqCxY", "sceUserServiceGetAccessibilityVibration", 1),
    (
        "hD-H81EN9Vg",
        "sceUserServiceGetAccessibilityZoomEnabled",
        0,
    ),
    (
        "O6IW1-Dwm-w",
        "sceUserServiceGetAccessibilityZoomFollowFocus",
        0,
    ),
    ("woNpu+45RLk", "sceUserServiceGetAgeLevel", AGE_LEVEL),
];

pub(crate) fn register(registry: &mut Registry) -> Result<(), RegistryError> {
    for &(nid, name, value) in SETTINGS {
        registry.register_with_arity(
            LIBRARY,
            nid,
            name,
            2,
            Arc::new(move |args| Ok(Value::Integer(setting(args, value)))),
        )?;
    }
    registry.register_with_arity(
        LIBRARY,
        "-sD02mFDBh4",
        "sceUserServiceGetGamePresets",
        2,
        Arc::new(|args| Ok(Value::Integer(game_presets(args)))),
    )
}

fn logged_in(args: &dyn Args) -> bool {
    args.integer(0).unwrap_or(0) as u32 == INITIAL_USER_ID
}

fn setting(args: &dyn Args, value: i32) -> u64 {
    let output = args.integer(1).unwrap_or(0);
    if output == 0 {
        return INVALID_ARGUMENT;
    }
    if !logged_in(args) {
        return NOT_LOGGED_IN;
    }
    match args.write_memory(output, &value.to_le_bytes()) {
        Ok(()) => 0,
        Err(_) => INVALID_ARGUMENT,
    }
}

fn game_presets(args: &dyn Args) -> u64 {
    let output = args.integer(1).unwrap_or(0);
    if output == 0 {
        return INVALID_ARGUMENT;
    }
    if !logged_in(args) {
        return NOT_LOGGED_IN;
    }
    let mut size = [0u8; 8];
    if args.read_memory(output, &mut size).is_err() {
        return INVALID_ARGUMENT;
    }
    let length = match u64::from_le_bytes(size) {
        0 => GAME_PRESETS_SIZE,
        given if given > GAME_PRESETS_SIZE as u64 => GAME_PRESETS_SIZE,
        given => (given as usize).max(8),
    };
    let mut presets = vec![0u8; length];
    presets[..8].copy_from_slice(&(GAME_PRESETS_SIZE as u64).to_le_bytes());
    match args.write_memory(output, &presets) {
        Ok(()) => 0,
        Err(_) => INVALID_ARGUMENT,
    }
}
