//! The AppKit event pump and the window's timer work: it drains NSEvents through the adapter,
//! dispatches the socket's commands, and drives the title, metrics and close flow exactly as the
//! Win32 message loop does (docs/13 §4.4).

use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use super::adapter::{self, Window};
use super::{actions, capture, presses, sizing, title};
use crate::constants::control as control_words;
use crate::constants::window as window_words;
use crate::model::FrontHost;
use crate::model::Shows;
use crate::model::control::Command;

pub struct State<'a> {
    pub host: &'a mut dyn FrontHost,
    pub session: &'a mut crate::services::session::Session,
    pub run_state: Option<String>,
    pub config: config::Config,
    pub restore: Option<sizing::Restore>,
    pub resizing: bool,
    pub error: Option<String>,
    pub feedback: String,
    pub cap_effective: Option<u32>,
    pub last_metrics: f64,
    pub title: title::Title,
    pub shows: Shows,
    pub close_started: Option<Instant>,
    /// What the control socket's axes hold until it lets go of them.
    pub scripted: input::formats::scripted::ScriptedAxes,
    /// The AppKit keyboard's held keys and the pad state it last sent (formats/keyboard).
    pub keyboard: input::formats::keyboard::Keyboard,
    pub keyboard_sent: input::model::source_state::Snapshot,
}

pub fn run(window: &Window, state: &mut State<'_>) -> Result<(), String> {
    loop {
        if poll_close(state) {
            return state.error.take().map_or(Ok(()), Err);
        }
        if state.close_started.is_none() {
            tick(window, state);
        }
        let event = window.next_event(1.0)?;
        match event.kind {
            adapter::EVENT_CLOSE => request_close(state),
            adapter::EVENT_KEY_DOWN => {
                if !actions::key_down(window, state, event.key_code) {
                    presses::app_key(state, event.key_code, true);
                }
            }
            adapter::EVENT_KEY_UP => presses::app_key(state, event.key_code, false),
            adapter::EVENT_RESIZE => {
                sizing::resize(state, event.width, event.height);
                sizing::apply_layer(window, state);
            }
            _ => {}
        }
    }
}

/// The close was asked for (the close button, Escape, or the socket's `quit`). The window stays
/// until the host's presentation has detached (`FrontHost::close_ready`).
pub fn request_close(state: &mut State<'_>) {
    if state.close_started.is_none() {
        state.close_started = Some(Instant::now());
        state.session.status.closing.store(true, Ordering::Release);
        state.host.quit_requested();
    }
}

/// True once the host's presentation has detached and the loop should end (the caller then
/// closes the window). While closing, normal timer work stops; only `close_ready` is polled.
fn poll_close(state: &mut State<'_>) -> bool {
    let Some(started) = state.close_started else {
        return false;
    };
    match state.host.close_ready() {
        Ok(true) => {
            state
                .session
                .logger
                .line("presentation detached; closing window");
            true
        }
        Ok(false) => started.elapsed() < Duration::from_secs(window_words::CLOSE_SECONDS),
        result => {
            let error = result
                .err()
                .unwrap_or_else(|| window_words::CLOSE_TIMEOUT.into());
            state
                .session
                .logger
                .line(&format!("{}: {error}", window_words::CLOSE_FAILED));
            // Never invalidate a surface still in use.
            std::process::abort();
        }
    }
}

fn tick(window: &Window, state: &mut State<'_>) {
    while let Ok(event) = state.session.input.try_recv() {
        presses::event(state, &event);
    }
    if let Some(output) = state.host.pad_output() {
        state.session.monitor.set_output(output);
    }
    while let Ok(request) = state.session.commands.try_recv() {
        let reply = command(window, state, request.command);
        let _ = request.reply.send(reply);
        if state.close_started.is_some() {
            return;
        }
    }
    title::tick(window, state);
    state
        .session
        .status
        .gpu_available
        .store(state.host.gpu_available(), Ordering::Release);
    let seconds = state.session.status.seconds();
    if seconds - state.last_metrics >= 1.0 {
        state.session.metrics.tick(&state.session.status);
        state.last_metrics = seconds;
    }
    let now = state.host.run_state();
    if now != state.run_state {
        if let Some(text) = &now {
            state.session.logger.line(&format!("run: {text}"));
        }
        state.run_state = now;
        if let Err(error) = window.set_run_state(state.run_state.as_deref().unwrap_or("")) {
            state.session.logger.line(&error);
        }
    }
    let shows = state.host.window_shows();
    if shows != state.shows {
        state
            .session
            .logger
            .line(&format!("window shows: {}", shows.text()));
        state.shows = shows;
    }
}

fn command(window: &Window, state: &mut State<'_>, command: Command) -> String {
    match command {
        Command::Action(action) => actions::execute(window, state, action),
        Command::Get(key) => match key.as_str() {
            "fps_limit" => format!("fps_limit {}\n", state.config.fps_limit),
            _ => format!("fullscreen {}\n", u8::from(state.config.fullscreen)),
        },
        Command::Status => {
            let text = actions::snapshot(state);
            let shows = state.host.window_shows().text();
            let test = state
                .session
                .test
                .as_ref()
                .map_or_else(String::new, |test| test.status(window.layer()));
            format!("{text}window_shows {shows}\n{test}")
        }
        Command::Focus if state.session.test.is_some() => {
            crate::constants::test_run::FOCUS_REFUSED.to_string()
        }
        Command::Focus => {
            let _ = window.show();
            "focused 1\n".to_string()
        }
        Command::Press { pressed, .. } => presses::press(state, &pressed, true),
        Command::Release(released) => presses::press(state, &released, false),
        Command::Key { key, down, .. } => presses::control_key(state, key, down),
        Command::Motion(motion) => presses::control_motion(state, motion),
        Command::Touch {
            x,
            y,
            pressed,
            duration: _,
        } => presses::touch(state, x, y, pressed),
        Command::Capture(path) => {
            let reply = capture::request(
                state,
                crate::model::actions::CaptureKind::Compatible,
                Some(path),
            );
            actions::feedback(window, state, &reply);
            reply
        }
        Command::Help => format!("{}\n", control_words::HELP),
        Command::Quit => {
            state.session.logger.line("quit: control socket");
            request_close(state);
            "quitting\n".to_string()
        }
        Command::Unsupported(name) => {
            format!("error: {name} {}\n", control_words::RUNTIME_UNAVAILABLE)
        }
    }
}
