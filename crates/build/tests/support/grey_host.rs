//! A front host whose thread presents a grey that changes with each frame, for the test-run
//! window's test; it counts what reaches it.

use std::io::{Read, Write};
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU8, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use front::model::{Frames, FrontHost, Key, Shows, VideoFrame};
use os::{GraphicsHost, GuestAccess, RegistryError, Surface};

#[path = "../../src/cli/play/panel.rs"]
mod panel;

use panel::StopPanel;

pub static WINDOW: AtomicIsize = AtomicIsize::new(0);
pub static STOP: AtomicBool = AtomicBool::new(false);
/// Asks a stopped run for one more frame and a blank flip, as a thread that outlives its run
/// could make; cleared once they were presented.
pub static LATE: AtomicBool = AtomicBool::new(false);
static CLOSING: AtomicBool = AtomicBool::new(false);
/// While set, the run presents nothing.
pub static HOLD: AtomicBool = AtomicBool::new(false);
/// Whether captures are given the last frame; without it they use `PrintWindow`.
pub static VIDEO: AtomicBool = AtomicBool::new(false);
/// Keys and button changes that reached the host.
pub static KEYS: AtomicU64 = AtomicU64::new(0);
pub static PRESSES: AtomicU64 = AtomicU64::new(0);
/// Every change of the axes that reached the host, and what it came from.
pub static AXES: Mutex<Vec<(String, input::Axes)>> = Mutex::new(Vec::new());
const RUNNING: &str = "Running the check.";
/// As long as a real reason, with its log's path.
const STOPPED: &str = "Stopped: lift guest stopped at gpu submit: a synthetic refusal, made up \
     for this check, which is as long as a real one so that it has to wrap over several lines. \
     The run's output is in D:\\a folder\\of the check\\lift-run.log.";
static SHADE: AtomicU8 = AtomicU8::new(0);
static GRAPHICS: OnceLock<Arc<OnceLock<gpu::Host>>> = OnceLock::new();

/// The frames shown so far.
#[allow(non_snake_case)]
pub fn FRAMES() -> u64 {
    let video = GRAPHICS.get().and_then(|video| video.get());
    video.map_or(0, gpu::Host::frames_shown)
}

struct Grey;

impl GuestAccess for Grey {
    fn read(&self, _: u64, bytes: &mut [u8]) -> Result<(), RegistryError> {
        bytes.fill(SHADE.fetch_add(3, Ordering::AcqRel));
        Ok(())
    }

    fn write(&self, _: u64, _: &[u8]) -> Result<(), RegistryError> {
        Ok(())
    }
}

pub const SURFACE: Surface = Surface {
    address: 0,
    width: 320,
    height: 180,
    pitch: 320,
    pixel_format: 0x8000_0000,
    tiled: false,
};

#[derive(Default)]
pub struct Host {
    thread: Option<std::thread::JoinHandle<()>>,
    panel: StopPanel,
    closing: Option<std::thread::JoinHandle<Result<(), String>>>,
}

impl FrontHost for Host {
    fn focus_changed(&mut self, _: bool) {}

    fn key_down(&mut self, _: Key) {
        KEYS.fetch_add(1, Ordering::AcqRel);
    }

    fn button_changed(&mut self, device: &str, _: input::Button, _: bool) {
        let count = if device == "control" { &PRESSES } else { &KEYS };
        count.fetch_add(1, Ordering::AcqRel);
    }

    fn axes_changed(&mut self, device: &str, axes: input::Axes) {
        let mut seen = AXES.lock().expect("axes");
        seen.push((device.to_owned(), axes));
    }

    fn touch_changed(&mut self, _: u32, _: u32, _: bool) {}

    /// The window is about to go: the presenter must have let go of it first.
    fn quit_requested(&mut self) {
        STOP.store(true, Ordering::Release);
        CLOSING.store(true, Ordering::Release);
        self.panel.close();
    }

    fn close_ready(&mut self) -> Result<bool, String> {
        if self
            .thread
            .as_ref()
            .is_some_and(|thread| !thread.is_finished())
            || !self.panel.stopped()
        {
            return Ok(false);
        }
        if let Some(thread) = self.thread.take() {
            thread.join().expect("presenter");
        }
        if let Some(worker) = &self.closing {
            if !worker.is_finished() {
                return Ok(false);
            }
            self.closing
                .take()
                .expect("close worker")
                .join()
                .expect("close")?;
            return Ok(true);
        }
        let video = Arc::clone(GRAPHICS.get().expect("graphics"));
        self.closing = Some(std::thread::spawn(move || {
            if let Some(host) = video.get() {
                host.close_window().map_err(|error| error.to_string())?;
            }
            Ok(())
        }));
        Ok(false)
    }

    fn frames(&mut self) -> Frames {
        Frames {
            shown: FRAMES(),
            running: !STOP.load(Ordering::Acquire),
        }
    }

    /// As the player's own host answers (`cli/play/run.rs`).
    fn window_shows(&mut self) -> Shows {
        let video = GRAPHICS.get().and_then(|video| video.get());
        let covered = video.is_some_and(gpu::Host::covers_window);
        match (covered, STOP.load(Ordering::Acquire)) {
            (false, _) => Shows::Painted,
            (true, false) => Shows::Frames,
            (true, true) => self.panel.shows(),
        }
    }

    fn show_panel(&mut self, panel: VideoFrame) {
        let video = Arc::clone(GRAPHICS.get().expect("graphics"));
        self.panel.show(panel, move |panel| {
            let host = video.get().ok_or("no graphics")?;
            let shown = host.show_panel(panel.width, panel.height, &panel.bgra);
            shown.map_err(|error| error.to_string())
        });
    }

    fn run_state(&mut self) -> Option<String> {
        let stopped = STOP.load(Ordering::Acquire);
        Some(if stopped { STOPPED } else { RUNNING }.to_owned())
    }

    fn video_frame(&mut self) -> Option<VideoFrame> {
        if !VIDEO.load(Ordering::Acquire) {
            return None;
        }
        let (width, height, bgra) = GRAPHICS.get()?.get()?.last_frame()?;
        Some(VideoFrame {
            width,
            height,
            bgra,
        })
    }

    fn window_ready(&mut self, handle: isize) {
        WINDOW.store(handle, Ordering::Release);
        let video = Arc::clone(GRAPHICS.get_or_init(Arc::default));
        self.thread = Some(std::thread::spawn(move || {
            let options = gpu::HostOptions {
                window: Some(handle),
                frame_dump: None,
                pipeline_cache: None,
                ps4: false,
            };
            let host = video.get_or_init(|| gpu::Host::create(options).expect("host"));
            println!("graphics: {}", host.describe().expect("describe"));
            while !STOP.load(Ordering::Acquire) {
                if HOLD.load(Ordering::Acquire) {
                    std::thread::sleep(Duration::from_millis(33));
                    continue;
                }
                host.present(Some(&SURFACE), &Grey).expect("present");
                std::thread::sleep(Duration::from_millis(33));
            }
            // What stops a run: a refusal, here of a format that does not exist.
            let refused = Surface {
                pixel_format: 1,
                ..SURFACE
            };
            assert!(host.present(Some(&refused), &Grey).is_err());
            while !CLOSING.load(Ordering::Acquire) {
                if LATE.load(Ordering::Acquire) {
                    host.present(Some(&SURFACE), &Grey).expect("a late frame");
                    host.present(None, &Grey).expect("a late blank flip");
                    LATE.store(false, Ordering::Release);
                }
                std::thread::sleep(Duration::from_millis(33));
            }
        }));
    }
}

/// A 16 x 16 grey icon for the window.
pub fn icon() -> Vec<u8> {
    let mut bytes = Vec::new();
    let mut encoder = png::Encoder::new(&mut bytes, 16, 16);
    encoder.set_color(png::ColorType::Rgba);
    let mut writer = encoder.write_header().expect("icon");
    writer.write_image_data(&[128; 16 * 16 * 4]).expect("icon");
    drop(writer);
    bytes
}

/// Sends one line to this process's control pipe and reads the reply.
pub fn control(line: &str) -> String {
    let name = format!(r"\\.\pipe\psxrs_ctl_{}", std::process::id());
    let mut options = std::fs::OpenOptions::new();
    options.read(true).write(true);
    let open = || {
        std::thread::sleep(Duration::from_millis(20));
        options.open(&name).ok()
    };
    let mut pipe = (0..100).find_map(|_| open()).expect("the control pipe");
    writeln!(pipe, "{line}").expect("send");
    let mut reply = String::new();
    let _ = pipe.read_to_string(&mut reply);
    reply
}
