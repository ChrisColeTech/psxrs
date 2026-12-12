#![allow(clippy::expect_used)]

//! Opt-in (`PSXRS_VULKAN=1`): the real `front` window opens, a thread presents a known linear
//! surface through `gpu::Host` inside it (physical device 1), and the front's own control pipe
//! captures the window (`PrintWindow`) and closes it. The capture must show the surface's four
//! quadrants where the window's client area is.
//! With `PSXRS_DRAW_PROGRAMS=<the title file holding the programs>` the thread instead submits
//! the synthetic command buffer of `gpu/tests/support/scene.rs` (real GCN programs through
//! the executor and the device renderer) and flips the buffer it drew into; the capture must
//! show the three quads. `PSXRS_PRESENT_SECONDS` keeps the window up that long first.

#[path = "../../gpu/tests/support/scene.rs"]
mod scene;

use std::io::{Read, Write};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use front::model::{FrontHost, Key};
use os::{GraphicsHost, GuestAccess, RegistryError, Surface};

const WIDTH: u32 = 320;
const HEIGHT: u32 = 180;

struct Pattern;

impl GuestAccess for Pattern {
    /// Quadrants in B, G, R, A byte order: red, green over blue, white.
    fn read(&self, _: u64, bytes: &mut [u8]) -> Result<(), RegistryError> {
        for (index, texel) in bytes.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let (x, y) = (index as u32 % WIDTH, index as u32 / WIDTH);
            texel.copy_from_slice(&match (x < WIDTH / 2, y < HEIGHT / 2) {
                (true, true) => [0, 0, 255, 255],
                (false, true) => [0, 255, 0, 255],
                (true, false) => [255, 0, 0, 255],
                (false, false) => [255, 255, 255, 255],
            });
        }
        Ok(())
    }

    fn write(&self, _: u64, _: &[u8]) -> Result<(), RegistryError> {
        Ok(())
    }
}

struct Host {
    stop: Arc<AtomicBool>,
    video: Arc<std::sync::OnceLock<gpu::Host>>,
}

impl FrontHost for Host {
    fn focus_changed(&mut self, _: bool) {}
    fn key_down(&mut self, _: Key) {}
    fn button_changed(&mut self, _: &str, _: input::Button, _: bool) {}
    fn touch_changed(&mut self, _: u32, _: u32, _: bool) {}
    fn quit_requested(&mut self) {
        self.stop.store(true, Ordering::Release);
    }

    fn video_frame(&mut self) -> Option<front::model::VideoFrame> {
        let (width, height, bgra) = self.video.get()?.last_frame()?;
        Some(front::model::VideoFrame {
            width,
            height,
            bgra,
        })
    }

    fn window_ready(&mut self, handle: isize) {
        let (stop, video) = (Arc::clone(&self.stop), Arc::clone(&self.video));
        std::thread::spawn(move || {
            let host = video.get_or_init(|| {
                gpu::Host::create(gpu::HostOptions {
                    window: Some(handle),
                    frame_dump: None,
                    pipeline_cache: None,
                    ps4: false,
                })
                .expect("host")
            });
            println!("graphics: {}", host.describe().expect("describe"));
            let mut surface = Surface {
                address: 0,
                width: WIDTH,
                height: HEIGHT,
                pitch: WIDTH,
                pixel_format: 0x8000_0000,
                tiled: false,
            };
            let mut memory: Box<dyn GuestAccess> = Box::new(Pattern);
            if let Some(programs) = std::env::var_os("PSXRS_DRAW_PROGRAMS") {
                let file = std::fs::read(programs).expect("PSXRS_DRAW_PROGRAMS");
                let (scene, commands, drawn) = scene::build(&file);
                let none = os::CommandBuffer {
                    address: 0,
                    bytes: 0,
                };
                host.submit(&[(commands, none)], &scene).expect("submit");
                (memory, surface) = (Box::new(scene), drawn);
            }
            let mut flips = 0u32;
            while !stop.load(Ordering::Acquire) {
                host.present(Some(&surface), memory.as_ref())
                    .expect("present");
                flips += 1;
            }
            println!("flips: {flips}");
        });
    }
}

/// A 16 x 16 grey icon for the window.
fn icon() -> Vec<u8> {
    let mut bytes = Vec::new();
    let mut encoder = png::Encoder::new(&mut bytes, 16, 16);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().expect("icon header");
    writer.write_image_data(&[128; 16 * 16 * 4]).expect("icon");
    drop(writer);
    bytes
}

/// Sends one line to this process's control pipe (waiting for it to exist) and reads the reply.
fn control(line: &str) -> String {
    let name = format!(r"\\.\pipe\psxrs_ctl_{}", std::process::id());
    let open = || {
        std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open(&name)
    };
    let mut pipe = (0..50)
        .find_map(|_| {
            open().ok().or_else(|| {
                std::thread::sleep(Duration::from_millis(100));
                None
            })
        })
        .expect("the control pipe opens");
    pipe.write_all(format!("{line}\n").as_bytes())
        .expect("send");
    let mut reply = String::new();
    let _ = pipe.read_to_string(&mut reply);
    reply
}

#[test]
fn a_flip_shows_in_the_front_window_and_its_capture() {
    if std::env::var_os("PSXRS_VULKAN").is_none() {
        return;
    }
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("present-in-window");
    std::fs::create_dir_all(&folder).expect("folder");
    let shot = folder.join("capture.png");
    let _ = std::fs::remove_file(&shot);
    let window = std::thread::spawn({
        let folder = folder.clone();
        move || {
            let display = front::Display {
                title: "psxrs present check".to_owned(),
                icon_png: icon(),
                data_dir: folder,
                details: "present check".to_owned(),
                backend: "shell".to_owned(),
            };
            let mut host = Host {
                stop: Arc::new(AtomicBool::new(false)),
                video: Arc::default(),
            };
            front::run(&display, &mut host).expect("front");
        }
    });
    let seconds = std::env::var("PSXRS_PRESENT_SECONDS").ok();
    let seconds = seconds.and_then(|text| text.parse().ok()).unwrap_or(4);
    std::thread::sleep(Duration::from_secs(seconds));
    println!(
        "capture: {}",
        control(&format!("capture {}", shot.display())).trim()
    );
    println!("quit: {}", control("quit").trim());
    window.join().expect("window thread");
    let file = std::fs::File::open(&shot).expect("capture file");
    let mut reader = png::Decoder::new(std::io::BufReader::new(file))
        .read_info()
        .expect("png");
    let mut pixels = vec![0; reader.output_buffer_size().expect("size")];
    let info = reader.next_frame(&mut pixels).expect("frame");
    let step = pixels.len() / (info.width * info.height) as usize;
    let at = |x: u32, y: u32| {
        let start = (y * info.width + x) as usize * step;
        [pixels[start], pixels[start + 1], pixels[start + 2]]
    };
    let (w, h) = (info.width, info.height);
    println!("capture is {w} x {h}; centre quadrant samples:");
    if std::env::var_os("PSXRS_DRAW_PROGRAMS").is_some() {
        // The frame is the display buffer: the middle quad is the constant buffer's orange
        // and the right quad shows the texture's quadrants.
        let orange = at(w / 2, h / 2);
        assert!(orange[0] > 250 && orange[1].abs_diff(128) < 12 && orange[2] < 5);
        assert_eq!(at(3 * w / 4, 3 * h / 10), [255, 0, 0], "texture top left");
        assert_eq!(at(9 * w / 10, 7 * h / 10), [255, 255, 0], "bottom right");
        assert_eq!(at(w / 2, h / 20), [0, 0, 0], "above the quads");
        return;
    }
    assert_eq!(at(w / 4, h / 4), [255, 0, 0], "top left is red");
    assert_eq!(at(3 * w / 4, h / 4), [0, 255, 0], "top right is green");
    assert_eq!(at(w / 4, 3 * h / 4), [0, 0, 255], "bottom left is blue");
    assert_eq!(at(3 * w / 4, 3 * h / 4), [255, 255, 255]);
}
