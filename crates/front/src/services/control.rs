pub mod key;
pub mod motion;
mod press;

use std::path::PathBuf;

use crate::constants::control as words;
use crate::model::actions::{Action, CaptureKind};
use crate::model::control::Command;

pub fn parse(line: &str) -> Result<Command, String> {
    let line = line.trim();
    let (verb, arguments) = line.split_once(' ').unwrap_or((line, ""));
    match verb.to_ascii_lowercase().as_str() {
        "status" => Ok(Command::Status),
        "focus" => Ok(Command::Focus),
        "press" => press::press(arguments),
        "release" => press::release(arguments),
        "key" => key::key(arguments, true),
        "unkey" => key::key(arguments, false),
        "motion" => motion::motion(arguments),
        "touch" => touch(arguments),
        "capture" => capture(arguments),
        "shot" => shot(
            CaptureKind::Window,
            if arguments == "window" {
                ""
            } else {
                arguments.strip_prefix("window ").unwrap_or(arguments)
            },
        ),
        "fullres" => shot(CaptureKind::FullResolution, arguments),
        "game-shot" => shot(CaptureKind::Game, arguments),
        "controls" => Ok(Command::Action(Action::Help)),
        "diagnostics" => Ok(Command::Action(Action::Diagnostics)),
        "cheats" => Ok(Command::Action(Action::Cheats)),
        "record" => Ok(Command::Action(Action::Record)),
        "cap" => setting("fps_limit", arguments),
        "fullscreen" => setting("fullscreen", arguments),
        "set" => {
            let (key, value) = arguments.split_once(' ').unwrap_or((arguments, ""));
            setting(key, value)
        }
        "get" if matches!(arguments.trim(), "fps_limit" | "fullscreen") => {
            Ok(Command::Get(arguments.trim().to_owned()))
        }
        "help" => Ok(Command::Help),
        "quit" => Ok(Command::Quit),
        "threads" | "gfx" | "counters" | "gaps" => Ok(Command::Unsupported(verb.to_string())),
        "" => Err(words::HELP.to_string()),
        _ => Err(format!("{}: {verb}", words::UNKNOWN)),
    }
}

fn shot(kind: CaptureKind, arguments: &str) -> Result<Command, String> {
    let path = (!arguments.trim().is_empty()).then(|| PathBuf::from(arguments.trim()));
    Ok(Command::Action(Action::Capture(kind, path)))
}

fn setting(key: &str, value: &str) -> Result<Command, String> {
    let action = match (key, value.trim()) {
        ("fps_limit", "0") => Action::Cap(Some(0)),
        ("fps_limit", "60") => Action::Cap(Some(config::constants::HOST_FPS)),
        ("fullscreen", "0") => Action::Fullscreen(Some(false)),
        ("fullscreen", "1") => Action::Fullscreen(Some(true)),
        _ => return Err(crate::constants::actions::BAD_SETTING.to_owned()),
    };
    Ok(Command::Action(action))
}

fn touch(arguments: &str) -> Result<Command, String> {
    let values: Vec<&str> = arguments.split_whitespace().collect();
    let (Some(x), Some(y)) = (
        values.first().and_then(|value| value.parse::<u32>().ok()),
        values.get(1).and_then(|value| value.parse::<u32>().ok()),
    ) else {
        return Err(words::BAD_TOUCH.to_string());
    };
    let seconds = values
        .get(2)
        .map(|value| value.parse::<f64>())
        .transpose()
        .map_err(|_| words::BAD_TOUCH.to_string())?
        .unwrap_or(0.1);
    if !seconds.is_finite() || values.len() > 3 {
        return Err(words::BAD_TOUCH.to_owned());
    }
    Ok(Command::Touch {
        x: x.min(1279),
        y: y.min(719),
        pressed: true,
        duration: Some(std::time::Duration::from_secs_f64(seconds.clamp(0.0, 30.0))),
    })
}

fn capture(arguments: &str) -> Result<Command, String> {
    if arguments.trim().is_empty() {
        return Err(words::BAD_CAPTURE.to_string());
    }
    Ok(Command::Capture(PathBuf::from(arguments.trim())))
}

pub fn followup(command: &Command) -> Option<(std::time::Duration, Command)> {
    match command {
        Command::Press {
            pressed,
            duration: Some(duration),
        } => Some((*duration, Command::Release(pressed.clone()))),
        Command::Key {
            key,
            down: true,
            duration: Some(duration),
        } => Some((
            *duration,
            Command::Key {
                key: *key,
                down: false,
                duration: None,
            },
        )),
        Command::Touch {
            x,
            y,
            pressed: true,
            duration: Some(duration),
        } => Some((
            *duration,
            Command::Touch {
                x: *x,
                y: *y,
                pressed: false,
                duration: None,
            },
        )),
        _ => None,
    }
}

#[cfg(test)]
#[path = "tests/actions.rs"]
mod action_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use input::Button;

    #[test]
    fn nxrs_press_grammar_accepts_aliases_combos_and_duration() {
        let command = parse("press A+R2~0.25").expect("press");
        let Command::Press { pressed, duration } = command else {
            panic!("press command")
        };
        assert_eq!(pressed.buttons, [Button::Cross, Button::R2]);
        assert!(pressed.axes.is_empty());
        assert_eq!(duration, Some(std::time::Duration::from_millis(250)));
    }

    #[test]
    fn runtime_commands_are_honestly_unavailable() {
        assert!(matches!(parse("gfx"), Ok(Command::Unsupported(name)) if name == "gfx"));
        assert!(parse("press no-such-button").is_err());
    }

    #[test]
    fn timed_touch_has_a_release_followup() {
        let command = parse("touch 640 360 0.1").expect("touch");
        let (_, release) = followup(&command).expect("release");
        assert!(matches!(release, Command::Touch { pressed: false, .. }));
    }
}
