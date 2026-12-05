//! `--record <folder>`: the window's frames as numbered PNG files (`00000.png`, ...), written on a
//! thread of their own so the window keeps its pace, and `frames.times` with one line per written
//! frame: its number, a tab, the unix time it was drawn (the README GIF's capture).

use crate::constants::timing::{RECORD_DRAIN_MS, RECORD_TIMES};
use std::io::Write;
use std::sync::mpsc;

/// One drawn frame: its RGBA pixels and when it was drawn.
pub struct Frame {
    pub size: (u32, u32),
    pub rgba: Vec<u8>,
    pub unix: f64,
}

/// Where frames are sent; each clone sends to the same writer.
pub type FrameSink = mpsc::Sender<Frame>;

pub struct FrameRecord {
    sink: Option<FrameSink>,
    /// Says when the writer has written every frame sent to it.
    done: mpsc::Receiver<()>,
}

impl FrameRecord {
    /// Creates `folder` and its `frames.times`, and starts the writer.
    pub fn start(folder: &str) -> Result<FrameRecord, String> {
        let failed = |e: std::io::Error| format!("{folder}: {e}");
        std::fs::create_dir_all(folder).map_err(failed)?;
        let times_path = std::path::Path::new(folder).join(RECORD_TIMES);
        let mut times = std::fs::File::create(&times_path).map_err(failed)?;
        let (sink, frames) = mpsc::channel::<Frame>();
        let (finished, done) = mpsc::channel();
        let dir = folder.to_owned();
        std::thread::Builder::new()
            .name("frame-record".into())
            .spawn(move || {
                for (index, frame) in frames.into_iter().enumerate() {
                    let path = format!("{dir}/{index:05}.png");
                    let (w, h) = frame.size;
                    let line = match super::artwork_decode::write_png(&path, w, h, frame.rgba, w) {
                        Ok(()) => format!("{index:05}\t{:.3}", frame.unix),
                        Err(e) => format!("# {index:05} not written: {e}"),
                    };
                    let _ = writeln!(times, "{line}");
                }
                let _ = finished.send(());
            })
            .map_err(failed)?;
        Ok(FrameRecord {
            sink: Some(sink),
            done,
        })
    }

    pub fn sink(&self) -> Option<FrameSink> {
        self.sink.clone()
    }
}

/// The frames already sent are written before the recording ends (for at most a few seconds:
/// a screenshot the window never took keeps a sink open).
impl Drop for FrameRecord {
    fn drop(&mut self) {
        self.sink = None;
        let wait = std::time::Duration::from_millis(RECORD_DRAIN_MS);
        let _ = self.done.recv_timeout(wait);
    }
}

/// Now, in unix seconds.
pub fn unix_now() -> f64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0.0, |d| d.as_secs_f64())
}
