//! The run's frames per second in the window's caption. The loop samples the run's count (an
//! atomic) on its own thread and sets the AppKit caption when it changes (docs/13 §4.4).

use std::sync::atomic::Ordering;

use super::adapter::Window;
use super::message_loop::State;
use crate::model::frame_rate::{FrameRate, caption};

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

pub fn tick(window: &Window, state: &mut State<'_>) {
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
        state.title.shown = text.clone();
        if let Err(error) = window.set_title(&text) {
            state.session.logger.line(&error);
        }
    }
}
