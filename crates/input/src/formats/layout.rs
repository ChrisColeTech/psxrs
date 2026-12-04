//! `button_layout` and `button_map`, as nxrs reads them (`input/layout.rs`): a pad's buttons by
//! position (0 the right face button, 1 bottom, 2 top, 3 left, then the stick clicks, L1, R1,
//! L2, R2, Options, Create, and the D-pad left, up, right, down) mapped to the guest's buttons
//! at those positions.
//! - `button_layout=switch` (the default): identity, so on a PlayStation guest the right button
//!   is Circle and the bottom one Cross, as on the pad;
//! - `button_layout=xbox`: by the Xbox labels, which swaps right with bottom and top with left
//!   (bottom = nxrs's guest `a`, Circle here);
//! - `button_map=south:a ...`: per-button changes on top (physical:guest pairs, separated by
//!   spaces, commas, semicolons or tabs, any case), in nxrs's names; a guest of `none` drops the
//!   button.
//!
//! Physical pads only: the keyboard and the control pipe are not remapped. PS and the touch pad
//! click are not positions and pass through.

use crate::formats::sony::bit;
use crate::model::Button;

pub const SWITCH: u8 = 0;
pub const XBOX: u8 = 1;
const NONE: u8 = 0xff;

/// The guest button at each position.
const POSITIONS: [Button; 16] = [
    Button::Circle,
    Button::Cross,
    Button::Triangle,
    Button::Square,
    Button::L3,
    Button::R3,
    Button::L1,
    Button::R1,
    Button::L2,
    Button::R2,
    Button::Options,
    Button::Create,
    Button::Left,
    Button::Up,
    Button::Right,
    Button::Down,
];

#[rustfmt::skip]
const PHYSICAL: [(&str, u8); 20] = [
    ("east", 0), ("south", 1), ("north", 2), ("west", 3),
    ("circle", 0), ("cross", 1), ("triangle", 2), ("square", 3),
    ("lstick", 4), ("rstick", 5), ("l", 6), ("r", 7), ("zl", 8), ("zr", 9),
    ("plus", 10), ("minus", 11), ("left", 12), ("up", 13), ("right", 14), ("down", 15),
];
const GUEST: [&str; 16] = [
    "a", "b", "x", "y", "lstick", "rstick", "l", "r", "zl", "zr", "plus", "minus", "left", "up",
    "right", "down",
];
const PLACES: [&str; 4] = ["right", "bottom", "top", "left"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PadMap {
    /// to[physical position] = guest position, `NONE` for none.
    pub to: [u8; 16],
    pub layout: u8,
    pub overrides: u32,
}

impl Default for PadMap {
    fn default() -> Self {
        Self {
            to: std::array::from_fn(|index| index as u8),
            layout: SWITCH,
            overrides: 0,
        }
    }
}

fn layout_id(value: &str) -> Option<u8> {
    match value {
        "" | "switch" | "nintendo" | "position" | "positions" => Some(SWITCH),
        "xbox" | "label" | "labels" => Some(XBOX),
        _ => None,
    }
}

fn physical(name: &str) -> Option<u8> {
    PHYSICAL.iter().find(|(n, _)| *n == name).map(|(_, at)| *at)
}

fn guest(name: &str) -> Option<u8> {
    if name == "none" {
        return Some(NONE);
    }
    GUEST.iter().position(|g| *g == name).map(|at| at as u8)
}

/// The table, how many parts were refused, and the first refusal's words (an unknown layout
/// falls back to switch; a bad entry is skipped), as nxrs's `build`.
pub fn build(layout: &str, map: &str) -> (PadMap, u32, String) {
    let (mut bad, mut error) = (0, String::new());
    let id = layout_id(layout).unwrap_or_else(|| {
        bad += 1;
        error = format!("unknown button_layout '{layout}' (switch or xbox)");
        SWITCH
    });
    let mut table = PadMap {
        layout: id,
        ..PadMap::default()
    };
    if id == XBOX {
        table.to[..4].copy_from_slice(&[1, 0, 3, 2]);
    }
    for token in map.split([' ', ',', ';', '\t']).filter(|t| !t.is_empty()) {
        let token = token.to_ascii_lowercase();
        let pair = token
            .split_once(':')
            .and_then(|(from, to)| Some((physical(from)?, guest(to)?)));
        match pair {
            Some((from, to)) => {
                table.to[usize::from(from)] = to;
                table.overrides += 1;
            }
            None => {
                if bad == 0 {
                    error =
                        format!("bad button_map entry '{token}' (physical:guest, e.g. south:a)");
                }
                bad += 1;
            }
        }
    }
    (table, bad, error)
}

/// A pad's buttons (`bit` order) through the table.
pub fn apply(table: &PadMap, buttons: u32) -> u32 {
    let mut out = buttons;
    for button in POSITIONS {
        out &= !(1 << bit(button));
    }
    for (from, button) in POSITIONS.iter().enumerate() {
        let to = table.to[from];
        if buttons & 1 << bit(*button) != 0 && to != NONE {
            out |= 1 << bit(POSITIONS[usize::from(to)]);
        }
    }
    out
}

/// "switch (Circle=right Cross=bottom Triangle=top Square=left)" and the overrides, for the log.
pub fn describe(table: &PadMap) -> String {
    let xbox = table.layout == XBOX;
    let mut text = format!("{} (", if xbox { "xbox" } else { "switch" });
    for (index, button) in POSITIONS[..4].iter().enumerate() {
        let place = if xbox { [1, 0, 3, 2][index] } else { index };
        let gap = if index > 0 { " " } else { "" };
        text.push_str(&format!("{gap}{button}={}", PLACES[place]));
    }
    text.push(')');
    if table.overrides > 0 {
        let base = build(if xbox { "xbox" } else { "switch" }, "").0;
        text.push_str(" button_map:");
        for at in (0..16).filter(|at| table.to[*at] != base.to[*at]) {
            let from = PHYSICAL.iter().find(|(_, p)| usize::from(*p) == at);
            let to = table.to[at];
            let to = if to == NONE {
                "none"
            } else {
                GUEST[usize::from(to)]
            };
            text.push_str(&format!(" {}:{to}", from.map_or("?", |(name, _)| *name)));
        }
    }
    text
}
