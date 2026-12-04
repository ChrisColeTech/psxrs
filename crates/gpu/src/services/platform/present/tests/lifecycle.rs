//! Grant-only background fixture; default GPU1, explicit expected PCI required before opening.
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, mpsc};
use std::time::Duration;

use windows_sys::Win32::UI::WindowsAndMessaging::*;

use super::{Context, DisplayFormat, Presenter, SurfaceShape};

#[path = "one_submit.rs"]
mod one_submit;
#[path = "window_host.rs"]
mod window_host;
use crate::services::close_gate::CloseGate;
use window_host::{Watchdog, Window};

fn icon() -> Vec<u8> {
    let mut bytes = Vec::new();
    let mut encoder = png::Encoder::new(&mut bytes, 16, 16);
    encoder.set_color(png::ColorType::Rgb);
    let mut writer = encoder.write_header().expect("icon header");
    writer.write_image_data(&[128; 16 * 16 * 3]).expect("icon");
    drop(writer);
    bytes
}

fn control(line: &str) -> String {
    let name = format!(r"\\.\pipe\psxrs_ctl_{}", std::process::id());
    let mut pipe = (0..100)
        .find_map(|_| {
            let opened = std::fs::OpenOptions::new()
                .read(true)
                .write(true)
                .open(&name);
            if opened.is_err() {
                std::thread::sleep(Duration::from_millis(20));
            }
            opened.ok()
        })
        .expect("control pipe");
    writeln!(pipe, "{line}").expect("send");
    window_host::reply(&mut pipe, line)
}

fn capture(folder: &Path, name: &str, expected: [u8; 3]) {
    let relative = format!("captures/{name}.png");
    let reply = control(&format!("capture {relative}"));
    assert!(!reply.starts_with("error"), "{reply}");
    let path = folder.join(relative);
    let file = std::fs::File::open(&path).expect("capture");
    let mut reader = png::Decoder::new(std::io::BufReader::new(file))
        .read_info()
        .expect("png");
    let mut pixels = vec![0; reader.output_buffer_size().expect("size")];
    let info = reader.next_frame(&mut pixels).expect("pixels");
    let step = info.buffer_size() / (info.width * info.height) as usize;
    let at = (info.height / 2 * info.width + info.width / 2) as usize * step;
    assert_eq!(&pixels[at..at + 3], &expected, "{}", path.display());
    println!(
        "capture: {} ({} x {})",
        path.display(),
        info.width,
        info.height
    );
}

#[test]
fn repeated_present_resize_and_panel() {
    if std::env::var_os("PSXRS_PRESENT_LIFECYCLE").is_none() {
        return;
    }
    let index = std::env::var("PSXRS_PRESENT_GPU")
        .ok()
        .map(|s| s.parse().expect("GPU index"))
        .unwrap_or(1);
    let expected = std::env::var("PSXRS_PRESENT_PCI").expect("explicit granted PCI address");
    let _watchdog = Watchdog::start();
    let context = Arc::new(Context::create_for(index, true).expect("context"));
    let place = context.place;
    let pci = format!(
        "{:08x}:{:02x}:{:02x}.{}",
        place.domain, place.bus, place.device, place.function
    );
    println!(
        "P07a fixture PID {} GPU {index} PCI {pci}",
        std::process::id()
    );
    assert_eq!(pci, expected, "selected GPU differs from grant");
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/g33")
        .join(format!("window-{}", std::process::id()));
    let shared = root.join("shared");
    let folder = root.join("run");
    std::fs::create_dir_all(&shared).expect("shared");
    front::prepare_test_run().expect("test console");
    let beside = [shared.clone()];
    let places = front::Shared {
        beside: &beside,
        apart: &[],
    };
    let test = Arc::new(front::TestRun::open(&folder, true, places).expect("test run"));
    // SAFETY: only querying the foreground, never changing it.
    let foreground = unsafe { GetForegroundWindow() } as isize;
    let (send, receive) = mpsc::sync_channel(1);
    let gate = Arc::new(CloseGate::new(None));
    let window_gate = gate.clone();
    let window = std::thread::spawn(move || {
        let display = front::Display {
            title: "G33 background present lifecycle".into(),
            icon_png: icon(),
            data_dir: shared,
            details: "synthetic GPU regression".into(),
            backend: "shell".into(),
        };
        let mut host = Window {
            send,
            gate: window_gate,
            worker: None,
        };
        front::run_with(&display, &mut host, Some(test)).expect("front");
    });
    let handle = receive
        .recv_timeout(Duration::from_secs(20))
        .expect("window");
    println!("graphics: {}", context.device_name().expect("name"));
    let mut frames = 0;
    for generation in 0..3 {
        let mut owner = gate.enter().expect("open presentation");
        *owner = Some(Presenter {
            commands: super::Commands::create(&context).expect("commands"),
            upload: None,
            swapchain: Some(super::Swapchain::create(&context, handle).expect("swapchain")),
            context: Arc::clone(&context),
            shown: super::Shown::default(),
            panel: false,
        });
        let presenter = owner.as_mut().expect("presenter");
        let shape = SurfaceShape {
            width: 64,
            height: 64,
            pitch: 64,
            format: DisplayFormat::Bgra8Srgb,
        };
        for (size, (width, height)) in [(640, 480), (900, 600), (720, 540), (1000, 700)]
            .into_iter()
            .enumerate()
        {
            // SAFETY: resize only this test's window, without activation or z-order changes.
            unsafe {
                SetWindowPos(
                    handle as _,
                    std::ptr::null_mut(),
                    0,
                    0,
                    width,
                    height,
                    SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOZORDER,
                );
            }
            for _ in 0..96 {
                presenter
                    .present_surface(shape, |bytes| {
                        for texel in bytes.as_chunks_mut::<4>().0 {
                            texel.copy_from_slice(&[0, 0, 255, 255]);
                        }
                        Ok(())
                    })
                    .expect("frame");
            }
            capture(&folder, &format!("{generation}-{size}-frame"), [255, 0, 0]);
            presenter.present_blank().expect("blank");
        }
        one_submit::check(&context, presenter, 32);
        one_submit::grey(&context, presenter);
        capture(&folder, &format!("{generation}-grey"), [0x80; 3]);
        // SAFETY: minimize/restore this fixture's window without activation; no physical input.
        unsafe {
            ShowWindowAsync(handle as _, SW_SHOWMINNOACTIVE);
        }
        std::thread::sleep(Duration::from_millis(100));
        presenter.present_blank().expect("minimized blank");
        one_submit::check(&context, presenter, 2);
        // SAFETY: no activation when restoring the owned window.
        unsafe {
            ShowWindowAsync(handle as _, SW_SHOWNOACTIVATE);
        }
        std::thread::sleep(Duration::from_millis(100));
        frames += presenter.shown.count();
        assert_eq!(
            presenter.upload.as_ref().expect("upload").image.view(),
            ash::vk::ImageView::null(),
            "transfer-only presenter image has a view"
        );
        let panel = [0, 255, 0, 255].repeat(64 * 64);
        for _ in 0..32 {
            assert!(presenter.present_panel(64, 64, &panel).expect("panel"));
        }
        presenter
            .present_surface(shape, |bytes| {
                bytes.fill(255);
                Ok(())
            })
            .expect("late frame");
        presenter.present_blank().expect("late blank");
        capture(&folder, &format!("{generation}-panel"), [0, 255, 0]);
        let (_, last) = presenter
            .last_surface()
            .expect("retained frame")
            .expect("last frame");
        assert!(
            last.iter().all(|byte| *byte == 255),
            "panel changed retained late frame"
        );
        if generation < 2 {
            *owner = None;
        }
    }
    drop(context);
    let status = control("status");
    assert!(status.contains("test_run_used 0"), "{status}");
    assert!(control("quit").contains("quitting"));
    window.join().expect("window thread");
    assert!(gate.enter().is_err(), "new presentation after close");
    let mut retained = gate.retained().expect("retained presenter");
    let presenter = retained.as_mut().expect("last presenter");
    assert!(!presenter.has_window());
    assert!(
        presenter
            .last_surface()
            .expect("capture after detach")
            .is_some()
    );
    // SAFETY: only querying the foreground.
    assert_eq!(unsafe { GetForegroundWindow() } as isize, foreground);
    assert!(frames >= 1000);
    println!(
        "completed: {frames} accepted frames, 12 sizes, 3 minimizes, 96 panel presents, 3 lifetimes"
    );
}
