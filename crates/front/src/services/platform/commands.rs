use std::sync::atomic::Ordering;

use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::Graphics::Gdi::InvalidateRect;
use windows_sys::Win32::UI::WindowsAndMessaging::SetForegroundWindow;

use crate::constants::control;
use crate::model::control::Command;

use super::screenshot::capture;
use super::{actions, choice, message_loop::State, presses, test_window, title};

pub fn tick(hwnd: HWND, state: &mut State<'_>) {
    if super::closing::poll(hwnd, state) {
        return;
    }
    choice::display(hwnd, state);
    if state.close_started.is_some() {
        return;
    }
    while let Ok(event) = state.session.input.try_recv() {
        match event {
            input::Event::Connected { device } => {
                state
                    .session
                    .logger
                    .line(&format!("input: {device} connected"));
            }
            input::Event::Disconnected { device } => {
                presses::disconnect(state, &device);
                state
                    .session
                    .logger
                    .line(&format!("input: {device} disconnected"));
            }
            input::Event::Button {
                device,
                button: input,
                pressed,
            } => presses::button(state, &device, input, pressed),
            input::Event::Axes { device, axes } => presses::real_axes(state, &device, axes),
            input::Event::Motion { device, motion } => presses::motion(state, &device, motion),
        }
    }
    choice::finish_pad(state);
    if let Some(output) = state.host.pad_output() {
        state.session.monitor.set_output(output);
    }
    while let Ok(request) = state.session.commands.try_recv() {
        choice::poll(state);
        let reply = command(hwnd, state, request.command);
        let _ = request.reply.send(reply);
        if state.close_started.is_some() {
            return;
        }
    }
    choice::settled(state);
    title::tick(hwnd, state);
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
        repaint(hwnd);
    }
    let shows = state.host.window_shows();
    if shows != state.shows {
        let line = format!("window shows: {}", shows.text());
        state.session.logger.line(&line);
        let repaints = shows.takes_panel() && !state.shows.takes_panel();
        state.shows = shows;
        if repaints {
            repaint(hwnd);
        }
    }
}

/// The whole window is painted again (and the host is given the picture when it takes it).
pub fn repaint(hwnd: HWND) {
    // SAFETY: hwnd is the live shell window; a null rect is its whole client area.
    unsafe { InvalidateRect(hwnd, std::ptr::null(), 0) };
}

pub(super) fn command(hwnd: HWND, state: &mut State<'_>, command: Command) -> String {
    match command {
        Command::Action(action) => actions::execute(hwnd, state, action),
        Command::Get(key) => match key.as_str() {
            "fps_limit" => format!("fps_limit {}\n", state.config.fps_limit),
            _ => format!("fullscreen {}\n", u8::from(state.config.fullscreen)),
        },
        Command::Status => {
            let test = test_window::status(hwnd, state);
            let shows = state.host.window_shows().text();
            let text = actions::snapshot(state);
            let choice = state.choice.status();
            format!("{text}window_shows {shows}\n{choice}{test}")
        }
        Command::Focus if state.session.test.is_some() => {
            crate::constants::test_run::FOCUS_REFUSED.to_string()
        }
        Command::Focus => {
            // SAFETY: hwnd is the live shell window and this merely requests foreground activation.
            let focused = unsafe { SetForegroundWindow(hwnd) } != 0;
            format!("focused {}\n", u8::from(focused))
        }
        Command::Press { .. }
        | Command::Key { down: true, .. }
        | Command::Touch { pressed: true, .. }
            if state.help =>
        {
            crate::constants::actions::MODAL_INPUT.to_owned()
        }
        Command::Press { pressed, .. } => presses::control(state, &pressed, true),
        Command::Release(released) => presses::control(state, &released, false),
        Command::Key { key, down, .. } => {
            presses::key(state, key, down, true);
            let reply = crate::services::control::key::reply(key, down);
            state
                .session
                .logger
                .line(&format!("input: control {}", reply.trim_end()));
            reply
        }
        Command::Motion(motion) => {
            if !state.choice.active() {
                state.host.motion_changed(input::constants::CONTROL, motion);
            }
            let reply = crate::services::control::motion::reply(&motion);
            let line = format!("input: control {}", reply.trim_end());
            state.session.logger.line(&line);
            reply
        }
        Command::Touch { x, y, pressed, .. } => {
            if state.choice.active() {
                return format!("touch {} {x} {y}\n", if pressed { "down" } else { "up" });
            }
            state.host.touch_changed(x, y, pressed);
            state
                .session
                .status
                .touch_down
                .store(pressed, Ordering::Release);
            state
                .session
                .status
                .input_events
                .fetch_add(1, Ordering::AcqRel);
            state.session.logger.line(&format!(
                "input: control touch {} {x} {y}",
                if pressed { "pressed" } else { "released" }
            ));
            format!("touch {} {x} {y}\n", if pressed { "down" } else { "up" })
        }
        Command::Capture(path) => {
            let reply = capture(hwnd, state, path);
            actions::feedback(hwnd, state, &reply);
            reply
        }
        Command::Help => control::HELP.to_string() + "\n",
        Command::Quit => {
            state.session.logger.line("quit: control pipe");
            super::closing::request(state);
            "quitting\n".to_string()
        }
        Command::Unsupported(name) => {
            format!("error: {name} {}\n", control::RUNTIME_UNAVAILABLE)
        }
    }
}
