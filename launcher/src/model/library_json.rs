//! The library file's JSON: read with defaults and clamps, written with every key; keys this
//! launcher does not know are kept.

use super::game_json;
use super::json_fields::{bool_of, f32_of, int_of, str_of, str_or};
use super::library::{ConsolePanel, Library, WindowPlacement};
use crate::constants::theme::DEFAULT_ACCENT;
use serde_json::{Map, Value, json};

const KNOWN: &[&str] = &[
    "schema",
    "games",
    "outputRoot",
    "psxrsBuild",
    "jobs",
    "viewMode",
    "coverWidth",
    "showBackground",
    "colorMode",
    "accentColor",
    "window",
    "consolePanel",
];
const CONSOLE_KEY: &str = "consolePanel";

/// The settings of a schema-1 document (`o`); the games are read by the caller, which checks them
/// against the disk.
pub fn settings_from(o: &Map<String, Value>, lib: &mut Library) {
    lib.output_root = str_of(o, "outputRoot");
    lib.psxrs_build = str_of(o, "psxrsBuild");
    lib.jobs = int_of(o, "jobs", 8).clamp(1, 64);
    lib.view_mode = int_of(o, "viewMode", 0).clamp(0, 1);
    lib.cover_width = int_of(o, "coverWidth", 180).clamp(130, 240);
    lib.show_background = bool_of(o, "showBackground", true);
    let mode = str_or(o, "colorMode", "dark");
    lib.color_mode = if mode == "light" { mode } else { "dark".into() };
    lib.accent_color = str_or(o, "accentColor", DEFAULT_ACCENT);
    lib.window = o
        .get("window")
        .and_then(Value::as_object)
        .map(|w| WindowPlacement {
            x: f32_of(w, "x", 0.0),
            y: f32_of(w, "y", 0.0),
            width: f32_of(w, "width", 1280.0),
            height: f32_of(w, "height", 800.0),
            maximized: bool_of(w, "maximized", false),
        });
    if let Some(c) = o.get(CONSOLE_KEY).and_then(Value::as_object) {
        lib.console = ConsolePanel {
            visible: bool_of(c, "visible", false),
            right: str_of(c, "side") == "right",
            floating: bool_of(c, "floating", false),
            size: f32_of(c, "size", crate::constants::layout::CONSOLE_DEFAULT),
        };
    }
    lib.extra = o
        .iter()
        .filter(|(k, _)| !KNOWN.contains(&k.as_str()))
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
}

pub fn to_json(lib: &Library) -> Value {
    let mut o = lib.extra.clone();
    let side = if lib.console.right { "right" } else { "bottom" };
    let c = &lib.console;
    let console = json!({"visible": c.visible, "side": side, "floating": c.floating,
        "size": c.size.round() as i64});
    let known = json!({
        "schema": 1, "games": lib.games.iter().map(game_json::to_json).collect::<Vec<_>>(),
        "outputRoot": lib.output_root, "psxrsBuild": lib.psxrs_build,
        "jobs": lib.jobs, "viewMode": lib.view_mode, "coverWidth": lib.cover_width,
        "showBackground": lib.show_background, "colorMode": lib.color_mode,
        "accentColor": lib.accent_color, CONSOLE_KEY: console,
    });
    if let Value::Object(map) = known {
        o.extend(map);
    }
    if let Some(w) = &lib.window {
        let place = json!({"x": w.x.round() as i64, "y": w.y.round() as i64,
            "width": w.width.round() as i64, "height": w.height.round() as i64,
            "maximized": w.maximized});
        o.insert("window".into(), place);
    }
    Value::Object(o)
}
