//! The window's size: fullscreen and back, and what is remembered of it. The exchange is the
//! adapter's `toggleFullScreen:` and `setFrame:`; sizes are content points, and the CAMetalLayer
//! drawable is kept at points x the backing scale (2x on Retina, docs/13 §4.4).

use std::sync::atomic::Ordering;

use super::adapter::Window;
use super::message_loop::State;

/// macOS `toggleFullScreen:` is symmetric: it returns the window to its pre-fullscreen frame on
/// its own, so there is nothing to remember. The `Some` presence here marks that the window is
/// fullscreen, exactly as the Win32 `Restore` record does.
#[derive(Clone, Copy, Debug)]
pub struct Restore;

pub fn initial_fullscreen(window: &Window, state: &mut State<'_>) {
    if state.config.fullscreen {
        enter(window, state);
    }
    apply_layer(window, state);
}

pub fn toggle(window: &Window, state: &mut State<'_>) {
    if state.restore.take().is_some() {
        if window.toggle_fullscreen().is_err() {
            state.error = Some("could not leave fullscreen".into());
        }
        set_fullscreen(state, false);
        return;
    }
    enter(window, state);
}

fn enter(window: &Window, state: &mut State<'_>) {
    if state.restore.is_some() {
        set_fullscreen(state, true);
        return;
    }
    state.resizing = true;
    match window.toggle_fullscreen() {
        Ok(()) => {
            state.restore = Some(Restore);
            set_fullscreen(state, true);
        }
        Err(error) => {
            set_fullscreen(state, false);
            state.session.logger.line(&error);
            state.error = Some(error);
        }
    }
    state.resizing = false;
}

/// Records the content size a resize event reports, and keeps the layer drawable sized to it.
pub fn resize(state: &mut State<'_>, width: f64, height: f64) {
    let (width, height) = (width.round() as u32, height.round() as u32);
    if width == 0 || height == 0 {
        return;
    }
    state.config.width = width;
    state.config.height = height;
    let status = &state.session.status;
    status.width.store(width, Ordering::Release);
    status.height.store(height, Ordering::Release);
}

/// The CAMetalLayer's drawable size follows the content size and the backing scale.
pub fn apply_layer(window: &Window, state: &State<'_>) {
    let scale = window.scale();
    window.set_layer_size(
        f64::from(state.config.width) * scale,
        f64::from(state.config.height) * scale,
    );
}

fn set_fullscreen(state: &mut State<'_>, fullscreen: bool) {
    state.config.fullscreen = fullscreen;
    state
        .session
        .status
        .fullscreen
        .store(fullscreen, Ordering::Release);
}
