//! How often the run shows a frame: the frames shown since the last sample over the real time
//! since it, about once a second, so a stall shows a falling number and then 0.0.

/// How far apart the samples are, in seconds.
const PERIOD: f64 = 1.0;

/// The frames a run has shown in the window, and whether it is still going.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Frames {
    pub shown: u64,
    pub running: bool,
}

#[derive(Debug, Default)]
pub struct FrameRate {
    /// When the current sample started (seconds), and the frames shown by then.
    since: Option<(f64, u64)>,
    fps: Option<f64>,
}

impl FrameRate {
    /// The frames per second at `now` (seconds). None before the first frame (a rate needs one
    /// period after it), and once the run has stopped.
    pub fn sample(&mut self, now: f64, frames: Frames) -> Option<f64> {
        if !frames.running || frames.shown == 0 {
            *self = Self::default();
            return None;
        }
        let (at, shown) = *self.since.get_or_insert((now, frames.shown));
        let elapsed = now - at;
        if elapsed >= PERIOD {
            self.fps = Some(frames.shown.saturating_sub(shown) as f64 / elapsed);
            self.since = Some((now, frames.shown));
        }
        self.fps
    }
}

/// The window's caption: the title, then the rate when there is one.
pub fn caption(title: &str, fps: Option<f64>) -> String {
    match fps {
        Some(fps) => format!("{title}  |  {fps:.1} FPS"),
        None => title.to_owned(),
    }
}
