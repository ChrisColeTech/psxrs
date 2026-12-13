use windows_sys::Win32::Foundation::HWND;

use super::{help_window, message_loop::State, screenshot, sizing, title};
use crate::constants::actions as words;
use crate::model::actions::Action;

/// Both keyboard and pipe reach the same effect and the same visible/logged result.
pub fn execute(hwnd: HWND, state: &mut State<'_>, action: Action) -> String {
    let reply = match action {
        Action::Help if state.choice.active() && !state.help => {
            crate::constants::choice::UNAVAILABLE.to_owned()
        }
        Action::Help => help_window::toggle(hwnd, state),
        Action::Fullscreen(value) => fullscreen(hwnd, state, value),
        Action::Cap(value) => cap(state, value),
        Action::Capture(kind, path) => screenshot::request(hwnd, state, kind, path),
        Action::Diagnostics => {
            let snapshot = snapshot(state);
            match crate::services::diagnostics::write(&state.session.run_dir, &snapshot) {
                Ok(path) => path.display().to_string(),
                Err(error) => format!("error: {error}"),
            }
        }
        Action::Cheats => words::CHEATS_UNAVAILABLE.to_owned(),
        Action::Record => words::RECORD_UNAVAILABLE.to_owned(),
    };
    feedback(hwnd, state, &reply);
    format!("{}\n", reply.trim())
}

pub fn feedback(hwnd: HWND, state: &mut State<'_>, reply: &str) {
    state.feedback = reply.trim().replace(['\r', '\n'], " ");
    state.session.logger.line(&state.feedback);
    title::tick(hwnd, state);
}

fn save(state: &State<'_>) -> Result<(), String> {
    state
        .config
        .save(&state.session.config_path)
        .map_err(|error| error.to_string())
}

fn cap(state: &mut State<'_>, value: Option<u32>) -> String {
    let fps = value.unwrap_or(if state.config.fps_limit == 0 {
        config::constants::HOST_FPS
    } else {
        0
    });
    if let Err(error) = state.host.set_fps_limit(fps) {
        return format!("error: {error}");
    }
    state.config.fps_limit = fps;
    state.cap_effective = Some(fps);
    match save(state) {
        Ok(()) => format!("host cap {fps}; {}", words::APPLIED_SAVED),
        Err(error) => format!("error: host cap {fps} {}: {error}", words::SAVE_FAILED),
    }
}

fn fullscreen(hwnd: HWND, state: &mut State<'_>, value: Option<bool>) -> String {
    if state.session.test.is_some() && value != Some(false) {
        return crate::constants::test_run::FOCUS_REFUSED.to_owned();
    }
    let wanted = value.unwrap_or(!state.config.fullscreen);
    if state.help {
        // Preference changes while help is open take effect when it closes.
        state.config.fullscreen = wanted;
    } else if wanted != state.restore.is_some() {
        sizing::toggle(hwnd, state);
        if let Some(error) = state.error.take() {
            return format!("error: {error}");
        }
    }
    match save(state) {
        Ok(()) => format!(
            "fullscreen {}; saved{}",
            u8::from(wanted),
            if state.help { words::AFTER_HELP } else { "" }
        ),
        Err(error) => format!("error: fullscreen {}: {error}", words::SAVE_FAILED),
    }
}

pub fn snapshot(state: &mut State<'_>) -> String {
    let text = state.session.status.text(&state.session.monitor.devices());
    let runtime = state.host.diagnostics();
    let input = &state.axes.sent;
    format!(
        "{text}host_cap {}\nhost_cap_effective {:?}\nhelp {}\ninput_focused {}\nlast_action {}\n\
        cpu_seconds {:.3}\nprivate_mb {:.3}\ninput_sources {:?}\neffective_input {:?}\n{runtime}",
        state.config.fps_limit,
        state.cap_effective,
        state.help,
        u8::from(state.axes.sources.focused),
        state.feedback,
        super::process::cpu_seconds(),
        super::process::private_mb(),
        state.axes.sources,
        input
    )
}
