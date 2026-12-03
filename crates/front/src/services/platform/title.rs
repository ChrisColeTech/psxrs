//! The run's frames per second in the window's title. The window's timer samples the run's count
//! (an atomic, so no present ever waits for it) and posts a message when the caption changes; the
//! message's handler sets it, on the window's own thread and with nothing locked.

use std::sync::atomic::Ordering;

use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::UI::WindowsAndMessaging::{PostMessageW, SetWindowTextW, WM_APP};

use super::message_loop::State;
use crate::model::frame_rate::{FrameRate, caption};

pub const MESSAGE: u32 = WM_APP + 1;

pub struct Title {
    /// The caption without a rate.
    name: String,
    rate: FrameRate,
    shown: String,
}

impl Title {
    pub fn new(name: &str) -> Self {
        Self {
            name: name.to_owned(),
            rate: FrameRate::default(),
            shown: name.to_owned(),
        }
    }
}

pub fn tick(hwnd: HWND, state: &mut State<'_>) {
    let frames = state.host.frames();
    let status = &state.session.status;
    let fps = state.title.rate.sample(status.seconds(), frames);
    status.frames.store(frames.shown, Ordering::Release);
    status.set_fps(fps.unwrap_or(0.0));
    let base = caption(&state.title.name, fps);
    let cap = state
        .cap_effective
        .map(|fps| format!(" | cap {fps}"))
        .unwrap_or_default();
    let text = format!("{base}{cap} | {}", state.feedback);
    if text != state.title.shown {
        state.title.shown = text;
        // SAFETY: hwnd is the live window whose timer this is; the message carries no pointer.
        unsafe { PostMessageW(hwnd, MESSAGE, 0, 0) };
    }
}

pub fn show(hwnd: HWND, title: &Title) {
    let text: Vec<u16> = title.shown.encode_utf16().chain([0]).collect();
    // SAFETY: hwnd is the live window handling its message; text is NUL-terminated and owned here.
    unsafe { SetWindowTextW(hwnd, text.as_ptr()) };
}
