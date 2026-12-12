#![cfg(windows)]
#![allow(clippy::expect_used)]

//! Opt-in (`PSXRS_VULKAN=1`): the title of the real `front` window while a thread presents a
//! surface through `gpu::Host` (physical device 1). First a blank and a refused flip, which are not
//! frames, then 20 frames a second for `PSXRS_PRESENT_SECONDS` (5), then a stall, then the end of
//! the run. The control pipe's status must agree with the title.

use std::io::{Read, Write};
use std::sync::Arc;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU8, Ordering};
use std::time::{Duration, Instant};

use front::model::{Frames, FrontHost, Key};
use os::{GraphicsHost, GuestAccess, RegistryError, Surface};
use windows_sys::Win32::UI::WindowsAndMessaging::GetWindowTextW;

const RATE: u32 = 20;
const NAME: &str = "psxrs title check - psxrs";
static WINDOW: AtomicIsize = AtomicIsize::new(0);
/// 0 waiting, 1 presenting, 2 stalled, 3 over
static PHASE: AtomicU8 = AtomicU8::new(0);
static READY: AtomicBool = AtomicBool::new(false);

struct Grey;

impl GuestAccess for Grey {
    fn read(&self, _: u64, bytes: &mut [u8]) -> Result<(), RegistryError> {
        bytes.fill(0x80);
        Ok(())
    }

    fn write(&self, _: u64, _: &[u8]) -> Result<(), RegistryError> {
        Ok(())
    }
}

fn present(host: &gpu::Host) {
    let surface = Surface {
        address: 0,
        width: 320,
        height: 180,
        pitch: 320,
        pixel_format: 0x8000_0000,
        tiled: false,
    };
    let refused = Surface {
        pixel_format: 1,
        ..surface
    };
    host.present(None, &Grey).expect("a blank flip");
    assert!(host.present(Some(&refused), &Grey).is_err());
    assert_eq!(host.frames_shown(), 0, "neither showed a frame");
    READY.store(true, Ordering::Release);
    let mut next = Instant::now();
    while PHASE.load(Ordering::Acquire) < 3 {
        if PHASE.load(Ordering::Acquire) == 1 {
            host.present(Some(&surface), &Grey).expect("present");
        }
        next += Duration::from_secs(1) / RATE;
        std::thread::sleep(next.saturating_duration_since(Instant::now()));
    }
}

#[derive(Default)]
struct Host {
    video: Arc<OnceLock<gpu::Host>>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl FrontHost for Host {
    fn focus_changed(&mut self, _: bool) {}
    fn key_down(&mut self, _: Key) {}
    fn button_changed(&mut self, _: &str, _: input::Button, _: bool) {}
    fn touch_changed(&mut self, _: u32, _: u32, _: bool) {}
    fn quit_requested(&mut self) {}

    fn frames(&mut self) -> Frames {
        Frames {
            shown: self.video.get().map_or(0, gpu::Host::frames_shown),
            running: self.thread.as_ref().is_some_and(|run| !run.is_finished()),
        }
    }

    fn window_ready(&mut self, handle: isize) {
        WINDOW.store(handle, Ordering::Release);
        let video = Arc::clone(&self.video);
        self.thread = Some(std::thread::spawn(move || {
            let options = gpu::HostOptions {
                window: Some(handle),
                frame_dump: None,
                pipeline_cache: None,
                ps4: false,
            };
            present(video.get_or_init(|| gpu::Host::create(options).expect("host")));
        }));
    }
}

fn title() -> String {
    let mut text = [0u16; 256];
    let window = WINDOW.load(Ordering::Acquire) as _;
    // SAFETY: the handle is this process's window, and the buffer's length is passed with it.
    let length = unsafe { GetWindowTextW(window, text.as_mut_ptr(), 256) };
    String::from_utf16_lossy(&text[..length as usize])
}

fn control(line: &str) -> String {
    let name = format!(r"\\.\pipe\psxrs_ctl_{}", std::process::id());
    let mut pipe = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(name)
        .expect("the control pipe");
    writeln!(pipe, "{line}").expect("send");
    let mut reply = String::new();
    let _ = pipe.read_to_string(&mut reply);
    reply
}

/// The rate the title shows, when it shows one.
fn shown_rate() -> Option<f64> {
    let title = title();
    println!("title: {title}");
    let rate = title.strip_prefix(NAME).expect("the game's title first");
    let rate = rate.strip_prefix("  |  ")?.strip_suffix(" FPS")?;
    Some(rate.parse().expect("a number"))
}

#[test]
fn the_title_follows_the_frames_shown() {
    if std::env::var_os("PSXRS_VULKAN").is_none() {
        return;
    }
    let seconds = std::env::var("PSXRS_PRESENT_SECONDS").ok();
    let seconds = seconds.and_then(|text| text.parse().ok()).unwrap_or(5);
    let folder = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("title-fps");
    std::fs::create_dir_all(&folder).expect("folder");
    let window = std::thread::spawn(move || {
        let mut icon = Vec::new();
        let mut encoder = png::Encoder::new(&mut icon, 16, 16);
        encoder.set_color(png::ColorType::Rgba);
        let mut writer = encoder.write_header().expect("icon");
        writer.write_image_data(&[128; 16 * 16 * 4]).expect("icon");
        drop(writer);
        let display = front::Display {
            title: "psxrs title check".to_owned(),
            icon_png: icon,
            data_dir: folder,
            details: "title check".to_owned(),
            backend: "shell".to_owned(),
        };
        front::run(&display, &mut Host::default()).expect("front");
    });
    let wait = |seconds| std::thread::sleep(Duration::from_secs_f64(seconds));
    let limit = Instant::now() + Duration::from_secs(60);
    while !READY.load(Ordering::Acquire) {
        assert!(Instant::now() < limit, "the presenter did not start");
        wait(0.1);
    }
    wait(1.5);
    assert_eq!(shown_rate(), None, "before the first frame");

    PHASE.store(1, Ordering::Release);
    wait(f64::from(seconds));
    let steady = shown_rate().expect("a rate");
    assert!((steady - f64::from(RATE)).abs() < 2.5, "{steady}");
    let status = control("status");
    println!("{status}");
    let number = |key: &str| -> f64 {
        let line = status.lines().find_map(|line| line.strip_prefix(key));
        line.expect("the line").trim().parse().expect("a number")
    };
    assert!((number("fps ") - f64::from(RATE)).abs() < 2.5);
    assert!(number("frame ") > f64::from(RATE) * f64::from(seconds - 1));

    PHASE.store(2, Ordering::Release);
    wait(2.5);
    assert_eq!(shown_rate(), Some(0.0), "stalled");

    PHASE.store(3, Ordering::Release);
    wait(0.5);
    assert_eq!(shown_rate(), None, "over");
    assert!(control("quit").contains("quitting"));
    window.join().expect("window thread");
}
