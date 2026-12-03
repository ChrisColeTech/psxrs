//! The window's size: fullscreen and back, and what is remembered of it.

use std::sync::atomic::Ordering;

use windows_sys::Win32::Foundation::{HWND, LPARAM};

use super::fullscreen;
use super::message_loop::State;

pub fn initial_fullscreen(hwnd: HWND, state: &mut State<'_>) {
    initial_with(state, || fullscreen::enter(hwnd));
}

pub(super) fn initial_with(
    state: &mut State<'_>,
    enter: impl FnOnce() -> Result<fullscreen::Restore, String>,
) {
    if state.config.fullscreen {
        enter_with(state, enter);
    }
}

pub fn toggle(hwnd: HWND, state: &mut State<'_>) {
    if let Some(restore) = state.restore.take() {
        state.resizing = true;
        fullscreen::leave(hwnd, &restore);
        set_fullscreen(state, false);
        state.resizing = false;
    } else {
        enter_with(state, || fullscreen::enter(hwnd));
    }
}

/// Initial preference, modal restoration and explicit toggle publish the same actual outcome.
fn enter_with(state: &mut State<'_>, enter: impl FnOnce() -> Result<fullscreen::Restore, String>) {
    if state.restore.is_some() {
        set_fullscreen(state, true);
        return;
    }
    state.resizing = true;
    let outcome = enter();
    state.resizing = false;
    match outcome {
        Ok(restore) => {
            state.restore = Some(restore);
            set_fullscreen(state, true);
        }
        Err(error) => {
            set_fullscreen(state, false);
            state.session.logger.line(&error);
            state.error = Some(error);
        }
    }
}

fn set_fullscreen(state: &mut State<'_>, fullscreen: bool) {
    state.config.fullscreen = fullscreen;
    let status = &state.session.status;
    status.fullscreen.store(fullscreen, Ordering::Release);
}

pub fn resize(state: &mut State<'_>, lparam: LPARAM) {
    let packed = lparam as u32;
    let width = packed & 0xffff;
    let height = packed >> 16;
    if width > 0 && height > 0 {
        state.config.width = width;
        state.config.height = height;
        let status = &state.session.status;
        status.width.store(width, Ordering::Release);
        status.height.store(height, Ordering::Release);
    }
}
