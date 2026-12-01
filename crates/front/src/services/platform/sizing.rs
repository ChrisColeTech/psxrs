//! The window's size: fullscreen and back, and what is remembered of it.

use std::sync::atomic::Ordering;

use windows_sys::Win32::Foundation::{HWND, LPARAM};

use super::fullscreen;
use super::message_loop::State;

pub fn initial_fullscreen(hwnd: HWND, state: &mut State<'_>) {
    if state.config.fullscreen {
        state.resizing = true;
        match fullscreen::enter(hwnd) {
            Ok(restore) => state.restore = Some(restore),
            Err(error) => state.error = Some(error),
        }
        state.resizing = false;
    }
}

pub fn toggle(hwnd: HWND, state: &mut State<'_>) {
    state.resizing = true;
    if let Some(restore) = state.restore.take() {
        fullscreen::leave(hwnd, &restore);
        set_fullscreen(state, false);
    } else {
        match fullscreen::enter(hwnd) {
            Ok(restore) => {
                state.restore = Some(restore);
                set_fullscreen(state, true);
            }
            Err(error) => state.error = Some(error),
        }
    }
    state.resizing = false;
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
