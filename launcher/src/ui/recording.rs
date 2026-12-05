//! `--record <folder>`: while the window is open, its frame is taken `RECORD_FPS` times a second
//! (an open dialog drawn inside the main window, as for `--screenshot`) and handed to the
//! `FrameRecord` writer. The window repaints at that rate while recording.

use crate::constants::timing::RECORD_FPS;
use crate::flows::{Frame, FrameRecord, unix_now};

pub struct Recording {
    record: FrameRecord,
    /// When the next frame is taken, in egui seconds.
    next: f64,
}

impl Recording {
    pub fn new(record: FrameRecord) -> Recording {
        Recording { record, next: 0.0 }
    }
}

pub fn step(ctx: &egui::Context, recording: &mut Option<Recording>) {
    let Some(r) = recording else {
        return;
    };
    let now = ctx.input(|i| i.time);
    let interval = 1.0 / RECORD_FPS;
    if now >= r.next
        && let Some(sink) = r.record.sink()
    {
        // on the cadence, or from now when a frame came late
        r.next = if now - r.next < interval {
            r.next + interval
        } else {
            now + interval
        };
        ctx.request_screenshot(move |image| {
            let [w, h] = image.size;
            let rgba = image.pixels.iter().flat_map(|c| c.to_array()).collect();
            let _ = sink.send(Frame {
                size: (w as u32, h as u32),
                rgba,
                unix: unix_now(),
            });
        });
    }
    ctx.request_repaint_after(std::time::Duration::from_secs_f64((r.next - now).max(0.0)));
}
