//! Keep dispatching Win32 messages while the host retires WSI off the window thread.
use super::message_loop::State;
use crate::constants::window as words;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};
use windows_sys::Win32::{Foundation::HWND, UI::WindowsAndMessaging::DestroyWindow};

pub(super) fn request(state: &mut State<'_>) {
    if state.close_started.is_none() {
        state.close_started = Some(Instant::now());
        state.session.status.closing.store(true, Ordering::Release);
        state.host.quit_requested();
    }
}

/// True while closing: normal timer work must not request another panel/capture/device call.
pub(super) fn poll(hwnd: HWND, state: &mut State<'_>) -> bool {
    let Some(started) = state.close_started else {
        return false;
    };
    let result = state.host.close_ready();
    match result {
        Ok(true) => {
            state
                .session
                .logger
                .line("presentation detached; destroying window");
            // SAFETY: the host has acknowledged detachment; only the owning UI thread destroys.
            unsafe { DestroyWindow(hwnd) };
        }
        Ok(false) if started.elapsed() < Duration::from_secs(words::CLOSE_SECONDS) => {}
        result => {
            let error = result.err().unwrap_or_else(|| words::CLOSE_TIMEOUT.into());
            state
                .session
                .logger
                .line(&format!("{}: {error}", words::CLOSE_FAILED));
            eprintln!("{}: {error}", words::CLOSE_FAILED);
            // Never invalidate a surface still in use. The player's job ends its guest too.
            std::process::abort();
        }
    }
    true
}
