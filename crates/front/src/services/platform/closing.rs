//! Keep dispatching Win32 messages while the host retires WSI off the window thread.
use super::message_loop::State;
use crate::constants::window as words;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};
use windows_sys::Win32::{Foundation::HWND, UI::WindowsAndMessaging::DestroyWindow};

pub(super) fn request(state: &mut State<'_>) {
    if state.close_started.is_none() {
        state.close_started = Some(Instant::now());
        state.choice.hide();
        note(
            state,
            "close requested: the window stays until presentation detaches",
        );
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
            note(state, "presentation detached; destroying window");
            // SAFETY: the host has acknowledged detachment; only the owning UI thread destroys.
            let destroyed = unsafe { DestroyWindow(hwnd) } != 0;
            note(
                state,
                &format!("DestroyWindow returned (destroyed {destroyed})"),
            );
        }
        Ok(false) if started.elapsed() < Duration::from_secs(words::CLOSE_SECONDS) => {}
        result => {
            let error = result.err().map_or_else(
                || {
                    format!(
                        "fatal: {} timed out after {} s",
                        state.host.close_waiting_on(),
                        words::CLOSE_SECONDS
                    )
                },
                |error| format!("{}: {error}", words::CLOSE_FAILED),
            );
            note(state, &error);
            // Never invalidate a surface still in use. The player's job ends its guest too.
            std::process::abort();
        }
    }
    true
}

/// The run log line plus a wall-clock stamped stderr line, ordered with the GPU's own
/// close-order lines (G40).
fn note(state: &State<'_>, event: &str) {
    state.session.logger.line(event);
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();
    eprintln!(
        "{} {:.3} window: {event}",
        words::CLOSE_ORDER,
        now.as_secs_f64()
    );
}
