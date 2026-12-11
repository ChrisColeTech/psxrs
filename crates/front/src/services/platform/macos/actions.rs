//! What key and socket actions do, on macOS: the same effects as the Win32 `actions.rs`, applied
//! through the adapter (fullscreen, cap, capture, diagnostics) and the portable config save.

use std::path::PathBuf;

use super::adapter::Window;
use super::message_loop::State;
use super::sizing;
use crate::constants::actions as words;
use crate::model::actions::{Action, CaptureKind};

pub fn execute(window: &Window, state: &mut State<'_>, action: Action) -> String {
    let reply = match action {
        Action::Help => words::HELP_MACOS.to_owned(),
        Action::Fullscreen(value) => fullscreen(window, state, value),
        Action::Cap(value) => cap(state, value),
        Action::Capture(kind, path) => capture(window, state, kind, path),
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
    feedback(window, state, &reply);
    format!("{}\n", reply.trim())
}

pub fn feedback(window: &Window, state: &mut State<'_>, reply: &str) {
    state.feedback = reply.trim().replace(['\r', '\n'], " ");
    state.session.logger.line(&state.feedback);
    super::title::tick(window, state);
}

pub fn snapshot(state: &mut State<'_>) -> String {
    let text = state.session.status.text(&state.session.monitor.devices());
    let runtime = state.host.diagnostics();
    format!(
        "{text}host_cap {}\nhost_cap_effective {:?}\ncpu_seconds {:.3}\nprivate_mb {:.3}\n{runtime}",
        state.config.fps_limit,
        state.cap_effective,
        super::process::cpu_seconds(),
        super::process::private_mb(),
    )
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

fn fullscreen(window: &Window, state: &mut State<'_>, value: Option<bool>) -> String {
    if state.session.test.is_some() && value != Some(false) {
        return crate::constants::test_run::FOCUS_REFUSED.to_owned();
    }
    let wanted = value.unwrap_or(!state.config.fullscreen);
    if wanted != state.restore.is_some() {
        sizing::toggle(window, state);
        if let Some(error) = state.error.take() {
            return format!("error: {error}");
        }
    }
    match save(state) {
        Ok(()) => format!("fullscreen {}; saved", u8::from(wanted)),
        Err(error) => format!("error: fullscreen {}: {error}", words::SAVE_FAILED),
    }
}

fn capture(
    window: &Window,
    state: &mut State<'_>,
    kind: CaptureKind,
    path: Option<PathBuf>,
) -> String {
    let reply = super::capture::request(state, kind, path);
    feedback(window, state, &reply);
    reply
}

/// A key the window received, mapped to an action or the quit key (Apple virtual key codes).
/// True: an action consumed the key; False: feed it to the keyboard grammar instead.
pub fn key_down(window: &Window, state: &mut State<'_>, key_code: u16) -> bool {
    match key_code {
        ESCAPE => {
            state.host.key_down(crate::model::Key::Escape);
            super::message_loop::request_close(state);
            true
        }
        F11 => {
            sizing::toggle(window, state);
            true
        }
        F1 => {
            let _ = execute(window, state, Action::Help);
            true
        }
        F3 => {
            let _ = execute(window, state, Action::Capture(CaptureKind::Game, None));
            true
        }
        F4 => {
            let _ = execute(window, state, Action::Cap(None));
            true
        }
        F5 => {
            let _ = execute(window, state, Action::Diagnostics);
            true
        }
        F6 => {
            let _ = execute(window, state, Action::Cheats);
            true
        }
        F7 => {
            let _ = execute(window, state, Action::Record);
            true
        }
        F8 => {
            let _ = execute(
                window,
                state,
                Action::Capture(CaptureKind::FullResolution, None),
            );
            true
        }
        _ => false,
    }
}

const ESCAPE: u16 = 0x35;
const F1: u16 = 0x7a;
const F3: u16 = 0x63;
const F4: u16 = 0x76;
const F5: u16 = 0x60;
const F6: u16 = 0x61;
const F7: u16 = 0x62;
const F8: u16 = 0x64;
const F11: u16 = 0x67;
