#![cfg(windows)]
#![allow(clippy::expect_used)]

//! Opt-in, each alone (`PSXRS_STOP_PANEL_WINDOW=frames`, or `=no-frames`): what a real, quiet
//! test-run window shows of a run that stops. A thread presents greys through `gpu::Host`
//! (physical device 1); the captures are `PrintWindow`'s. They are skipped while a title runs,
//! and end themselves at once when the foreground window changes. No title, input or sound.

#[path = "support/grey_host.rs"]
mod grey_host;
#[path = "support/quiet_window.rs"]
mod quiet_window;

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use grey_host::{FRAMES, HOLD, Host, LATE, STOP, VIDEO, WINDOW, control, icon};
use quiet_window::{foreground, guard, title_runs, wait};
use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::Graphics::Gdi::InvalidateRect;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

/// Text is dark on the panel's white. A grey frame is neither, and has no edges.
const TEXT_TEXELS: usize = 200;

/// A capture's size, and its dark texels when most of it is white, or 0: the panel's text.
fn read(path: &Path) -> (u32, u32, usize) {
    let file = std::fs::File::open(path).expect("capture file");
    let mut reader = png::Decoder::new(std::io::BufReader::new(file))
        .read_info()
        .expect("png");
    let mut pixels = vec![0; reader.output_buffer_size().expect("size")];
    let info = reader.next_frame(&mut pixels).expect("frame");
    let texels = pixels.as_chunks::<3>().0;
    let white = texels.iter().filter(|texel| **texel == [255; 3]).count();
    let dark = |texel: &&[u8; 3]| texel.iter().all(|part| *part < 100);
    let text = match white * 2 < texels.len() {
        true => 0,
        false => texels.iter().filter(dark).count(),
    };
    (info.width, info.height, text)
}

fn capture(folder: &Path, name: &str) -> (u32, u32, usize) {
    let file = format!("captures\\{name}.png");
    let reply = control(&format!("capture {file}"));
    assert!(!reply.starts_with("error"), "{reply}");
    let found = read(&folder.join(file));
    println!("{name}: {} x {}, {} text texels", found.0, found.1, found.2);
    found
}

fn text_in(folder: &Path, name: &str) -> usize {
    capture(folder, name).2
}

/// Opens the window when `scenario` was asked for and nothing else could be disturbed.
fn open(scenario: &str) -> Option<(PathBuf, isize, JoinHandle<()>)> {
    if std::env::var("PSXRS_STOP_PANEL_WINDOW").ok()? != scenario {
        return None;
    }
    if title_runs() {
        println!("skipped: a title runs, and the owner may be using it");
        return None;
    }
    let root = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("stop-panel-{scenario}-{}", std::process::id()));
    let (shared, folder) = (root.join("shared"), root.join("run"));
    std::fs::create_dir_all(&shared).expect("shared");
    front::prepare_test_run().expect("a console");
    let beside = [shared.clone()];
    let places = front::Shared {
        beside: &beside,
        apart: &[],
    };
    let test = Arc::new(front::TestRun::open(&folder, true, places).expect("folder"));
    println!("captures: {}", folder.join("captures").display());
    let before = foreground();
    guard(before);
    HOLD.store(true, Ordering::Release);
    let window = std::thread::spawn(move || {
        let display = front::Display {
            title: "psxrs stop panel check".to_owned(),
            icon_png: icon(),
            data_dir: shared,
            details: "CUSA00000  stop panel check".to_owned(),
            backend: "shell".to_owned(),
        };
        front::run_with(&display, &mut Host::default(), Some(test)).expect("front");
    });
    wait(1500);
    Some((folder, before, window))
}

fn close(before: isize, window: JoinHandle<()>) {
    let status = control("status");
    assert!(status.contains("test_run_used 0"), "{status}");
    assert!(control("quit").contains("quitting"));
    window.join().expect("window thread");
    wait(300);
    assert_eq!(foreground(), before);
}

fn status_says(wanted: &str) {
    let status = control("status");
    let line = format!("\nwindow_shows {wanted}");
    assert!(status.contains(&line), "{wanted}: {status}");
}

#[test]
fn a_run_that_stops_before_its_first_frame_shows_its_panel() {
    let Some((folder, before, window)) = open("no-frames") else {
        return;
    };
    let running = text_in(&folder, "1-running");
    STOP.store(true, Ordering::Release);
    wait(1000);
    let stopped = text_in(&folder, "2-stopped");
    assert_eq!(FRAMES(), 0);
    status_says("panel\n");
    close(before, window);
    assert!(running > TEXT_TEXELS && stopped > 2 * running);
}

#[test]
fn a_run_that_stops_after_frames_shows_its_panel_over_the_last_one() {
    let Some((folder, before, window)) = open("frames") else {
        return;
    };
    assert!(text_in(&folder, "1-before-frames") > TEXT_TEXELS);
    HOLD.store(false, Ordering::Release);
    let limit = Instant::now() + Duration::from_secs(30);
    while FRAMES() < 30 {
        assert!(Instant::now() < limit, "no frames");
        wait(50);
    }
    assert_eq!(text_in(&folder, "2-frames"), 0, "frames cover the panel");
    status_says("frames\n");

    STOP.store(true, Ordering::Release);
    wait(1500);
    let stopped = text_in(&folder, "3-stopped");
    assert!(stopped > TEXT_TEXELS, "the panel shows after the stop");
    status_says("panel (the run has stopped");

    let shown = FRAMES();
    LATE.store(true, Ordering::Release);
    wait(500);
    assert!(!LATE.load(Ordering::Acquire), "it was presented");
    assert_eq!(text_in(&folder, "4-late-frame"), stopped, "it stays");
    assert_eq!(FRAMES(), shown, "a late frame is not shown, or counted");

    let hwnd = WINDOW.load(Ordering::Acquire) as HWND;
    for _ in 0..50 {
        // SAFETY: the window is this process's own; a null rect is its whole client area.
        unsafe { InvalidateRect(hwnd, std::ptr::null(), 0) };
        wait(10);
    }
    // SAFETY: as above; the window reads nothing through this message's null pointer.
    unsafe { SendMessageW(hwnd, WM_DPICHANGED, 0x0060_0060, 0) };
    wait(500);
    assert_eq!(text_in(&folder, "5-repainted"), stopped, "and after these");

    let mut sizes = Vec::new();
    for (index, (width, height)) in [(900, 500), (1700, 950)].into_iter().enumerate() {
        let flags = SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOZORDER;
        let none = std::ptr::null_mut();
        // SAFETY: the window is this process's own; it is sized without activation.
        unsafe { SetWindowPos(hwnd, none, 0, 0, width, height, flags) };
        wait(1000);
        let found = capture(&folder, &format!("6-resized-{index}"));
        assert!(found.2 > TEXT_TEXELS, "{width} x {height}");
        status_says("panel (the run has stopped");
        sizes.push((found.0, found.1));
    }
    assert!(sizes[0].0 < 900 && sizes[1].0 > 1600, "{sizes:?}");

    VIDEO.store(true, Ordering::Release);
    let last = capture(&folder, "7-last-frame");
    assert_eq!(last, (320, 180, 0), "captures still give the last frame");
    close(before, window);
}
