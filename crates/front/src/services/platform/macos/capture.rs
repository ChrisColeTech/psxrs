//! The window's picture as a PNG file, for the control socket's `capture` and F3. On macOS the
//! picture is the presenter's retained frame (`FrontHost::video_frame`): an in-process read-back,
//! never a screen copy (`screencapture`), so it needs no Screen Recording permission and is by
//! construction the window's own content (docs/13 §4.4). Without a presenter there is no
//! retained frame, and the capture refuses by name.

use std::path::PathBuf;
use std::sync::atomic::Ordering;

use super::message_loop::State;
use crate::constants::actions as words;
use crate::model::actions::CaptureKind;
use crate::services::output;

pub fn request(state: &mut State<'_>, kind: CaptureKind, path: Option<PathBuf>) -> String {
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
    let frame = match state.host.video_frame() {
        Some(video) => Ok(crate::services::capture::Frame {
            width: video.width,
            height: video.height,
            bgra: video.bgra,
        }),
        None => Err(words::NO_FRAME.to_owned()),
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
