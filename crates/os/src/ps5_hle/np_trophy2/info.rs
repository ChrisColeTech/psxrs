//! The game and trophy records a title reads: game details (152 bytes: groups, trophies and
//! the four grades, the title in 128), game data (24: the unlocked counts and the progress),
//! trophy details (1,312: id, grade, group, hidden and reward flags, the target as `{type,
//! value}` at +16, then name 128, description 1,024, reward 128) and trophy data (32: id,
//! unlocked flag, progress `{type, value}` at +8, the unlock tick at +24).
//!
//! reference-matched: AnyPS5 `NpTrophy2Types.hpp` (the layouts, the sizes asserted) and rps5e
//! `ps5hle/np_trophy2.rs` (the fields filled; a progress type 1 for a progressive trophy).

use std::collections::BTreeSet;

use super::package::{Package, Trophy};

pub(super) const GAME_DETAILS: usize = 152;
pub(super) const GAME_DATA: usize = 24;
pub(super) const TROPHY_DETAILS: usize = 1312;
pub(super) const TROPHY_DATA: usize = 32;
const TITLE: usize = 128;
const DESCRIPTION: usize = 1024;

fn put(bytes: &mut [u8], at: usize, value: u32) {
    bytes[at..at + 4].copy_from_slice(&value.to_le_bytes());
}

/// `text` truncated to leave its terminating NUL in `capacity` bytes.
fn put_text(bytes: &mut [u8], at: usize, capacity: usize, text: &str) {
    let mut length = text.len().min(capacity - 1);
    while !text.is_char_boundary(length) {
        length -= 1;
    }
    bytes[at..at + length].copy_from_slice(&text.as_bytes()[..length]);
}

/// The game's details and data, with `unlocked` the ids earned.
pub(super) fn game(package: &Package, unlocked: &BTreeSet<i32>) -> (Vec<u8>, Vec<u8>) {
    let mut details = vec![0; GAME_DETAILS];
    let mut data = vec![0; GAME_DATA];
    put(&mut details, 0, package.groups.len() as u32);
    put(&mut details, 4, package.trophies.len() as u32);
    let earned = |trophy: &&Trophy| unlocked.contains(&trophy.id);
    for grade in 1..=4u32 {
        let of_grade = || package.trophies.values().filter(move |t| t.grade == grade);
        put(
            &mut details,
            4 + 4 * grade as usize,
            of_grade().count() as u32,
        );
        put(
            &mut data,
            4 * grade as usize,
            of_grade().filter(earned).count() as u32,
        );
    }
    let count = package.trophies.values().filter(earned).count();
    put(&mut data, 0, count as u32);
    let percent = (100 * count)
        .checked_div(package.trophies.len())
        .unwrap_or(0);
    put(&mut data, 20, percent as u32);
    put_text(&mut details, 24, TITLE, &package.title);
    (details, data)
}

/// A trophy's details and data.
pub(super) fn trophy(trophy: &Trophy, unlocked: bool) -> (Vec<u8>, Vec<u8>) {
    let mut details = vec![0; TROPHY_DETAILS];
    put(&mut details, 0, trophy.id as u32);
    put(&mut details, 4, trophy.grade);
    put(&mut details, 8, trophy.group as u32);
    details[12] = u8::from(trophy.hidden);
    details[13] = u8::from(trophy.reward);
    let mut data = vec![0; TROPHY_DATA];
    put(&mut data, 0, trophy.id as u32);
    data[4] = u8::from(unlocked);
    if let Some(target) = trophy.target {
        put(&mut details, 16, 1);
        details[24..32].copy_from_slice(&target.to_le_bytes());
        put(&mut data, 8, 1);
        let progress = if unlocked { target } else { 0 };
        data[16..24].copy_from_slice(&progress.to_le_bytes());
    }
    put_text(&mut details, 32, TITLE, &trophy.name);
    put_text(&mut details, 160, DESCRIPTION, &trophy.detail);
    put_text(&mut details, 1184, TITLE, &trophy.reward_name);
    (details, data)
}
