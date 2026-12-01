use std::sync::atomic::Ordering;

use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::Graphics::Gdi::InvalidateRect;
use windows_sys::Win32::UI::WindowsAndMessaging::{DestroyWindow, SetForegroundWindow};

use crate::constants::control;
use crate::model::control::Command;

use super::{message_loop::State, title};

pub fn tick(hwnd: HWND, state: &mut State<'_>) {
    while let Ok(event) = state.session.input.try_recv() {
        match event {
            input::Event::Connected { device } => {
                state
                    .session
                    .logger
                    .line(&format!("input: {device} connected"));
            }
            input::Event::Disconnected { device } => {
                state
                    .session
                    .logger
                    .line(&format!("input: {device} disconnected"));
            }
            input::Event::Button {
                device,
                button: input,
                pressed,
            } => button(state, &device, input, pressed),
            input::Event::Axes { device, axes } => {
                state.host.axes_changed(&device, axes);
                state
                    .session
                    .status
                    .input_events
                    .fetch_add(1, Ordering::AcqRel);
            }
        }
    }
    if let Some(output) = state.host.pad_output() {
        state.session.monitor.set_output(output);
    }
    while let Ok(request) = state.session.commands.try_recv() {
        let reply = command(hwnd, state, request.command);
        let _ = request.reply.send(reply);
    }
    title::tick(hwnd, state);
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
        // SAFETY: hwnd is live; null rect repaints its whole client area with the new state.
        unsafe { InvalidateRect(hwnd, std::ptr::null(), 1) };
    }
}

fn command(hwnd: HWND, state: &mut State<'_>, command: Command) -> String {
    match command {
        Command::Status => state.session.status.text(&state.session.monitor.devices()),
        Command::Focus => {
            // SAFETY: hwnd is the live shell window and this merely requests foreground activation.
            let focused = unsafe { SetForegroundWindow(hwnd) } != 0;
            format!("focused {}\n", u8::from(focused))
        }
        Command::Press { buttons, .. } => {
            for input in &buttons {
                button(state, "control", *input, true);
            }
            format!(
                "pressed {}\n",
                buttons
                    .iter()
                    .map(|button| button.name())
                    .collect::<Vec<_>>()
                    .join("+")
            )
        }
        Command::Release(buttons) => {
            for input in &buttons {
                button(state, "control", *input, false);
            }
            format!(
                "released {}\n",
                buttons
                    .iter()
                    .map(|button| button.name())
                    .collect::<Vec<_>>()
                    .join("+")
            )
        }
        Command::Touch { x, y, pressed, .. } => {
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
        Command::Capture(path) => capture(hwnd, state, path),
        Command::Help => control::HELP.to_string() + "\n",
        Command::Quit => {
            state.session.logger.line("quit: control pipe");
            state.session.status.closing.store(true, Ordering::Release);
            state.host.quit_requested();
            // SAFETY: hwnd is the live shell window and destruction stays on its owning thread.
            unsafe { DestroyWindow(hwnd) };
            "quitting\n".to_string()
        }
        Command::Unsupported(name) => {
            format!("error: {name} {}\n", control::RUNTIME_UNAVAILABLE)
        }
    }
}

fn button(state: &mut State<'_>, device: &str, button: input::Button, pressed: bool) {
    state.host.button_changed(device, button, pressed);
    state
        .session
        .status
        .input_events
        .fetch_add(1, Ordering::AcqRel);
    state.session.logger.line(&format!(
        "input: {device} {button} {}",
        if pressed { "pressed" } else { "released" }
    ));
}

fn capture(hwnd: HWND, state: &mut State<'_>, path: std::path::PathBuf) -> String {
    let path = if path.is_absolute() {
        path
    } else {
        state.session.run_dir.join(path)
    };
    // A run that shows video hands over the frame it last presented: the window's swapchain is
    // not something PrintWindow can read while the desktop is not being composed.
    let frame = match state.host.video_frame() {
        Some(video) => Ok(crate::services::capture::Frame {
            width: video.width,
            height: video.height,
            bgra: video.bgra,
        }),
        None => super::capture::grab(hwnd),
    };
    let result = frame.and_then(|frame| crate::services::capture::write_png(&path, &frame));
    match result {
        Ok(()) => {
            state.session.status.captures.fetch_add(1, Ordering::AcqRel);
            state
                .session
                .logger
                .line(&format!("screenshot: {}", path.display()));
            format!("{}\n", path.display())
        }
        Err(error) => format!("error: {error}\n"),
    }
}

pub fn toggle_help(hwnd: HWND, state: &mut State<'_>) {
    state.help = !state.help;
    state.session.logger.line(if state.help {
        "F1: controls help opened"
    } else {
        "F1: controls help closed"
    });
    // SAFETY: hwnd is live; null rect invalidates its full client area without erasing first.
    unsafe { InvalidateRect(hwnd, std::ptr::null(), 0) };
}

pub fn hotkey_capture(hwnd: HWND, state: &mut State<'_>) {
    let path = state.session.run_dir.join("captures").join(format!(
        "screenshot-{}.png",
        state.session.status.captures.load(Ordering::Acquire) + 1
    ));
    let reply = capture(hwnd, state, path);
    if reply.starts_with("error:") {
        state.session.logger.line(reply.trim());
    }
}
