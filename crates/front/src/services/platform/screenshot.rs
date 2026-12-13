//! The window's picture as a PNG file, for the control pipe's `capture` and F3.

use std::path::PathBuf;
use std::sync::atomic::Ordering;

use windows_sys::Win32::Foundation::HWND;

use super::message_loop::State;
use crate::constants::actions as words;
use crate::model::actions::CaptureKind;
use crate::services::output;

/// Saves the picture at `path` (under the run's folder when it is not a full path) and returns
/// the pipe's reply. A test run saves only inside its own folder.
pub fn capture(hwnd: HWND, state: &mut State<'_>, path: PathBuf) -> String {
    request(hwnd, state, CaptureKind::Compatible, Some(path))
}

pub fn request(
    hwnd: HWND,
    state: &mut State<'_>,
    kind: CaptureKind,
    path: Option<PathBuf>,
) -> String {
    let prefix = match kind {
        CaptureKind::Game | CaptureKind::Compatible => words::SCREENSHOT,
        CaptureKind::FullResolution => words::FULLRES,
        CaptureKind::Window => words::WINDOW,
    };
    let path = path.unwrap_or_else(|| output::unique(&state.session.run_dir, prefix, "png"));
    let path = match output::resolve(&state.session.run_dir, &path) {
        Ok(path) => path,
        Err(error) => return format!("error: {error}\n"),
    };
    if let Some(test) = &state.session.test
        && let Err(error) = test.check(&path)
    {
        return format!("error: {error}\n");
    }
    // A run that shows video hands over the frame it last presented: the window's swapchain is
    // not something PrintWindow can read while the desktop is not being composed.
    let video = if kind == CaptureKind::Window {
        None
    } else {
        state.host.video_frame()
    };
    let frame = match video {
        video if kind == CaptureKind::Compatible && state.choice.pending() => {
            super::choice::compose(state, video)
        }
        _ if kind == CaptureKind::Compatible && state.host.choice_prompt().is_some() => {
            Err(crate::constants::choice::NO_PICTURE.to_owned())
        }
        Some(video) => Ok(crate::services::capture::Frame {
            width: video.width,
            height: video.height,
            bgra: video.bgra,
        }),
        None if matches!(kind, CaptureKind::Window | CaptureKind::Compatible) => {
            super::capture::grab(hwnd)
        }
        None => Err(crate::constants::actions::NO_FRAME.to_owned()),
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
