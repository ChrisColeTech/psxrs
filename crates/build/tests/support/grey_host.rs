//! A front host whose thread presents a grey that changes with each frame, for the test-run
//! window's test; it counts what reaches it.

use std::io::{Read, Write};
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU8, AtomicU64, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use front::model::{Frames, FrontHost, Key, VideoFrame};
use os::{GraphicsHost, GuestAccess, RegistryError, Surface};

pub static WINDOW: AtomicIsize = AtomicIsize::new(0);
pub static STOP: AtomicBool = AtomicBool::new(false);
/// Whether captures are given the last frame; without it they use `PrintWindow`.
pub static VIDEO: AtomicBool = AtomicBool::new(false);
/// Keys and button changes that reached the host.
pub static KEYS: AtomicU64 = AtomicU64::new(0);
pub static PRESSES: AtomicU64 = AtomicU64::new(0);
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

#[derive(Default)]
pub struct Host {
    thread: Option<std::thread::JoinHandle<()>>,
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

    fn touch_changed(&mut self, _: u32, _: u32, _: bool) {}

    /// The window is about to go: the presenter must have let go of it first.
    fn quit_requested(&mut self) {
        STOP.store(true, Ordering::Release);
        if let Some(thread) = self.thread.take() {
            thread.join().expect("presenter");
        }
    }

    fn frames(&mut self) -> Frames {
        Frames {
            shown: FRAMES(),
            running: !STOP.load(Ordering::Acquire),
        }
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
            };
            let host = video.get_or_init(|| gpu::Host::create(options).expect("host"));
            println!("graphics: {}", host.describe().expect("describe"));
            let surface = Surface {
                address: 0,
                width: 320,
                height: 180,
                pitch: 320,
                pixel_format: 0x8000_0000,
                tiled: false,
            };
            while !STOP.load(Ordering::Acquire) {
                host.present(Some(&surface), &Grey).expect("present");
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
