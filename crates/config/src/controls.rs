//! nxrs's controller keys with nxrs's names, defaults and ranges (nxrs
//! `src/config/src/options.rs`, `normalise`, and `input/mod.rs` `RumbleSettings::from_ini`);
//! nxrs writes them under `[Controls]`. The player edits them in the ini; psxrs never writes
//! them, and `Config::save` keeps every line it does not own.
//!
//! - `button_layout` (default `switch`): face buttons by position (`switch`, aliases `nintendo`,
//!   `position`, `positions`) or by the Xbox labels (`xbox`, aliases `label`, `labels`). Any other
//!   value is kept, and the input layer reports it and uses `switch`.
//! - `button_map` (default empty): physical:guest pairs on top of the layout.
//! - `rumble` (default `1`): anything but `0` lets the game's rumble reach the pads.
//! - `rumble_gain` (default `1.00`, 0 to 3) and `rumble_min` (default `0`, 0 to 0.9).

use std::path::Path;

use crate::ini::Error;

#[derive(Clone, Debug, PartialEq)]
pub struct Controls {
    pub button_layout: String,
    pub button_map: String,
    pub rumble: bool,
    pub rumble_gain: f32,
    pub rumble_min: f32,
}

impl Default for Controls {
    fn default() -> Self {
        Self {
            button_layout: "switch".to_owned(),
            button_map: String::new(),
            rumble: true,
            rumble_gain: 1.0,
            rumble_min: 0.0,
        }
    }
}

impl Controls {
    /// The section in `path`; a missing file or section is the defaults.
    pub fn load(path: &Path) -> Result<Self, Error> {
        match std::fs::read_to_string(path) {
            Ok(text) => Ok(Self::parse(&text)),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(error) => Err(Error::io(path, "read", error)),
        }
    }

    /// The keys in ini text, read as nxrs's `parse` reads them: in any section, `;` and `#` only
    /// as whole-line comments (`button_map` may hold semicolons), values trimmed; a key given
    /// twice takes its last value.
    pub fn parse(text: &str) -> Self {
        let mut controls = Self::default();
        for raw in text.lines() {
            let line = raw.trim_start();
            if line.starts_with([';', '#', '[']) {
                continue;
            }
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            let value = value.trim();
            match key.trim() {
                "button_layout" => controls.button_layout = layout(value),
                "button_map" => controls.button_map = value.to_owned(),
                "rumble" => controls.rumble = value != "0",
                "rumble_gain" => controls.rumble_gain = number(value, 1.0).clamp(0.0, 3.0),
                "rumble_min" => controls.rumble_min = number(value, 0.0).clamp(0.0, 0.9),
                _ => {}
            }
        }
        controls
    }
}

fn layout(value: &str) -> String {
    match value {
        "" | "switch" | "nintendo" | "position" | "positions" => "switch".to_owned(),
        "xbox" | "label" | "labels" => "xbox".to_owned(),
        other => other.to_owned(),
    }
}

fn number(value: &str, default: f32) -> f32 {
    value
        .parse::<f32>()
        .ok()
        .filter(|value| value.is_finite())
        .unwrap_or(default)
}
