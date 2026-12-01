//! The window's picture as a PNG file, for the control pipe's `capture` and F3.

use std::path::PathBuf;
use std::sync::atomic::Ordering;

use windows_sys::Win32::Foundation::HWND;

use super::message_loop::State;

/// Saves the picture at `path` (under the run's folder when it is not a full path) and returns
/// the pipe's reply. A test run saves only inside its own folder.
pub fn capture(hwnd: HWND, state: &mut State<'_>, path: PathBuf) -> String {
    let path = if path.is_absolute() {
        path
    } else {
        state.session.run_dir.join(path)
    };
    if let Some(test) = &state.session.test
        && let Err(error) = test.check(&path)
    {
        return format!("error: {error}\n");
    }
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
