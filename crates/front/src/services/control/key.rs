//! `key <name>[~seconds]` and `unkey <name>`: one keyboard key, sent the way the window's own
//! keyboard sends it, so a test run drives the keyboard grammar (WASD and IJKL for the sticks,
//! X/Z/C/V for the face buttons) without a focused window. A name is a letter or digit, or
//! `space`, `return`, `backspace`, `up`, `down`, `left`, `right`; a key that drives no pad input
//! is refused.

use input::formats::keyboard;

use crate::constants::control as words;
use crate::model::control::Command;

pub fn key(arguments: &str, down: bool) -> Result<Command, String> {
    let (name, duration) = match arguments.rsplit_once('~') {
        Some((name, seconds)) if down => {
            let seconds = seconds.trim().parse::<f64>().ok();
            let seconds = seconds.filter(|value| value.is_finite());
            let seconds = seconds.ok_or_else(|| words::BAD_KEY.to_string())?;
            (
                name,
                Some(std::time::Duration::from_secs_f64(seconds.clamp(0.0, 30.0))),
            )
        }
        Some(_) => return Err(words::BAD_KEY.to_string()),
        None => (arguments, None),
    };
    let key = canonical(name.trim()).filter(|key| keyboard::drives(*key));
    let key = key.ok_or_else(|| format!("{}: {}", words::BAD_KEY, name.trim()))?;
    Ok(Command::Key {
        key,
        down,
        duration,
    })
}

/// The canonical (Win32 virtual-key) identity of a key's name.
fn canonical(name: &str) -> Option<u32> {
    let named = match name.to_ascii_lowercase().as_str() {
        "space" => 0x20,
        "return" | "enter" => 0x0D,
        "backspace" | "delete" => 0x08,
        "left" => 0x25,
        "up" => 0x26,
        "right" => 0x27,
        "down" => 0x28,
        _ => {
            let mut characters = name.chars();
            let character = characters.next()?.to_ascii_uppercase();
            let single = characters.next().is_none() && character.is_ascii_alphanumeric();
            return single.then_some(u32::from(character));
        }
    };
    Some(named)
}

/// What a key's reply says: its canonical key, and whether it went down or up.
pub fn reply(key: u32, down: bool) -> String {
    format!("key {key:#04x} {}\n", if down { "down" } else { "up" })
}

#[cfg(test)]
#[path = "../tests/key.rs"]
mod tests;
