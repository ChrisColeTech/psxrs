//! `press` and `release`: buttons, sticks and part-pressed triggers, joined with `+`.

use input::Button;
use input::formats::scripted;

use crate::constants::control as words;
use crate::model::control::{Command, Pressed};

pub fn press(arguments: &str) -> Result<Command, String> {
    let (names, duration) = match arguments.rsplit_once('~') {
        Some((names, seconds)) => {
            let seconds = seconds
                .parse::<f64>()
                .ok()
                .filter(|value| value.is_finite())
                .ok_or_else(|| words::BAD_PRESS.to_string())?;
            (
                names,
                Some(std::time::Duration::from_secs_f64(seconds.clamp(0.0, 30.0))),
            )
        }
        None => (arguments, None),
    };
    Ok(Command::Press {
        pressed: pressed(names, words::BAD_PRESS)?,
        duration,
    })
}

pub fn release(arguments: &str) -> Result<Command, String> {
    pressed(arguments, words::BAD_RELEASE).map(Command::Release)
}

/// Every word is checked before any of them has an effect.
fn pressed(names: &str, usage: &str) -> Result<Pressed, String> {
    if names.trim().is_empty() {
        return Err(usage.to_string());
    }
    let mut pressed = Pressed::default();
    for name in names.split('+').map(str::trim) {
        let axes = scripted::parse(name).map_err(|_| format!("{}: {name}", words::BAD_AXIS))?;
        let Some(axes) = axes else {
            let button = Button::parse(name);
            let button = button.ok_or_else(|| format!("{}: {name}", words::BAD_BUTTON))?;
            pressed.buttons.push(button);
            continue;
        };
        for (axis, value) in axes {
            if pressed.axes.iter().any(|(named, _)| *named == axis) {
                return Err(format!("{}: {}", words::AXIS_TWICE, axis.name()));
            }
            pressed.axes.push((axis, value));
        }
    }
    Ok(pressed)
}

#[cfg(test)]
#[path = "../tests/press.rs"]
mod tests;
