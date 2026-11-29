use std::path::PathBuf;

use psxrs_input::Button;

use crate::constants::control as words;
use crate::model::control::Command;

pub fn parse(line: &str) -> Result<Command, String> {
    let line = line.trim();
    let (verb, arguments) = line.split_once(' ').unwrap_or((line, ""));
    match verb.to_ascii_lowercase().as_str() {
        "status" => Ok(Command::Status),
        "focus" => Ok(Command::Focus),
        "press" => press(arguments),
        "release" => buttons(arguments, words::BAD_RELEASE).map(Command::Release),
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

fn press(arguments: &str) -> Result<Command, String> {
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
        buttons: buttons(names, words::BAD_PRESS)?,
        duration,
    })
}

fn buttons(names: &str, usage: &str) -> Result<Vec<Button>, String> {
    if names.trim().is_empty() {
        return Err(usage.to_string());
    }
    names
        .split('+')
        .map(|name| {
            Button::parse(name.trim())
                .ok_or_else(|| format!("{}: {}", words::BAD_BUTTON, name.trim()))
        })
        .collect()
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
            buttons,
            duration: Some(duration),
        } => Some((*duration, Command::Release(buttons.clone()))),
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

    #[test]
    fn nxrs_press_grammar_accepts_aliases_combos_and_duration() {
        let command = parse("press A+R2~0.25").expect("press");
        let Command::Press { buttons, duration } = command else {
            panic!("press command")
        };
        assert_eq!(buttons, [Button::Cross, Button::R2]);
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
