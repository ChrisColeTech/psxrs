mod press;

use std::path::PathBuf;

use crate::constants::control as words;
use crate::model::control::Command;

pub fn parse(line: &str) -> Result<Command, String> {
    let line = line.trim();
    let (verb, arguments) = line.split_once(' ').unwrap_or((line, ""));
    match verb.to_ascii_lowercase().as_str() {
        "status" => Ok(Command::Status),
        "focus" => Ok(Command::Focus),
        "press" => press::press(arguments),
        "release" => press::release(arguments),
        "touch" => touch(arguments),
        "capture" | "shot" => capture(arguments),
        "help" => Ok(Command::Help),
        "quit" => Ok(Command::Quit),
        "fullres" | "threads" | "gfx" | "counters" | "gaps" | "record" => {
            Ok(Command::Unsupported(verb.to_string()))
        }
        "" => Err(words::HELP.to_string()),
        _ => Err(format!("{}: {verb}", words::UNKNOWN)),
    }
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
        .unwrap_or(0.1)
        .clamp(0.0, 30.0);
    Ok(Command::Touch {
        x: x.min(1279),
        y: y.min(719),
        pressed: true,
        duration: Some(std::time::Duration::from_secs_f64(seconds)),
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
