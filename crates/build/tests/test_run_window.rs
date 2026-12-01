#![cfg(windows)]
#![allow(clippy::expect_used)]

//! Opt-in (`PSXRS_TEST_RUN_WINDOW=1`, alone): a real test-run window (`front::run_with`) while a
//! thread presents changing greys through `gpu::Host` (physical device 1). It is skipped while a
//! title runs, and ends itself at once when the foreground window changes. Messages are posted
//! to its own window only. No title, controller or sound.

#[path = "support/grey_host.rs"]
mod grey_host;
#[path = "support/quiet_window.rs"]
mod quiet_window;

use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use grey_host::{AXES, FRAMES, Host, KEYS, PRESSES, STOP, VIDEO, WINDOW, control, icon};
use quiet_window::{foreground, guard, title_runs, wait};
use windows_sys::Win32::Foundation::{HWND, RECT};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

const SETTINGS: &str = "[window]\nwidth=1234\nheight=777\nfullscreen=true\n";

fn post(window: HWND, message: u32, wparam: usize) {
    // SAFETY: the window is this process's own, and the message carries no pointer.
    assert_ne!(unsafe { PostMessageW(window, message, wparam, 0) }, 0);
}

/// Whether `upper` is somewhere above `lower`.
fn is_above(upper: HWND, lower: HWND) -> bool {
    let mut next = lower;
    while !next.is_null() {
        // SAFETY: a plain query; a window that has gone ends the walk.
        next = unsafe { GetWindow(next, GW_HWNDPREV) };
        if next == upper {
            return true;
        }
    }
    false
}

/// The frames shown go up, and two captures, half a second apart, differ.
fn frames_go_on(folder: &Path, name: &str) {
    let shown = FRAMES();
    let mut pictures = Vec::new();
    for index in 0..2 {
        let file = format!("captures\\{name}-{index}.png");
        let reply = control(&format!("capture {file}"));
        assert!(!reply.starts_with("error"), "{reply}");
        pictures.push(std::fs::read(folder.join(file)).expect("capture"));
        wait(500);
    }
    println!("{name}: {} frames in a second", FRAMES() - shown);
    assert!(FRAMES() > shown + 5, "{name}: frames go on");
    assert_ne!(pictures[0], pictures[1], "{name}: the picture changes");
}

/// A plain window of this test over the whole of `window`, just above it, never active.
fn cover(window: HWND) -> HWND {
    let class: Vec<u16> = "STATIC\0".encode_utf16().collect();
    let extended = WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW;
    let none = std::ptr::null_mut();
    let flags = SWP_NOACTIVATE | SWP_SHOWWINDOW;
    // SAFETY: the class name ends in NUL, and both windows are this process's own.
    unsafe {
        let mut area: RECT = std::mem::zeroed();
        assert_ne!(GetWindowRect(window, &mut area), 0);
        let (width, height) = (area.right - area.left, area.bottom - area.top);
        let name = class.as_ptr();
        let made = CreateWindowExW(
            extended,
            name,
            name,
            WS_POPUP,
            0,
            0,
            1,
            1,
            none,
            none,
            none,
            std::ptr::null(),
        );
        assert!(!made.is_null());
        let above = GetWindow(window, GW_HWNDPREV);
        SetWindowPos(made, above, area.left, area.top, width, height, flags);
        made
    }
}

/// The pipe's sticks and triggers reach the host and no controller's do; a timed press lets go,
/// another is held after its client has gone, and a bad one changes nothing.
fn sticks_and_triggers() {
    assert!(AXES.lock().expect("axes").is_empty(), "no controller");
    let reply = control("press LUp+R2:0.5+Cross~0.1");
    assert_eq!(reply, "pressed Cross+left stick y 0+R2 pull 128\n");
    wait(300);
    control("press L0.5/-0.5");
    let refused = control("press Cross+L2:2");
    assert!(refused.contains("bad stick or trigger value"));
    wait(300);
    let rest = input::Axes::default();
    let (mut first, mut part) = (rest, rest);
    (first.left, first.r2) = ((128, 0), 128);
    part.left = (192, 192);
    let seen = || {
        let seen = AXES.lock().expect("axes");
        assert!(seen.iter().all(|(device, _)| device == "control"));
        seen.iter().map(|(_, axes)| *axes).collect::<Vec<_>>()
    };
    assert_eq!(seen(), [first, rest, part], "and the last is still held");
    let reply = control("release L0/0");
    assert_eq!(reply, "released left stick x+left stick y\n");
    assert_eq!(seen(), [first, rest, part, rest]);
    assert_eq!(PRESSES.load(Ordering::Acquire), 4, "Cross again, once");
}

#[test]
fn a_test_run_window_leaves_the_owner_alone() {
    if std::env::var_os("PSXRS_TEST_RUN_WINDOW").is_none() {
        return;
    }
    if title_runs() {
        println!("skipped: a title runs, and the owner may be using it");
        return;
    }
    let root = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("test-run-window-{}", std::process::id()));
    let (shared, folder) = (root.join("shared"), root.join("run"));
    std::fs::create_dir_all(&shared).expect("shared");
    let settings = shared.join("psxrs.ini");
    std::fs::write(&settings, SETTINGS).expect("settings");
    front::prepare_test_run().expect("a console");
    let beside = [shared.clone()];
    let places = front::Shared {
        beside: &beside,
        apart: &[],
    };
    let test = Arc::new(front::TestRun::open(&folder, true, places).expect("folder"));
    let before = foreground();
    guard(before);
    let window = std::thread::spawn(move || {
        let display = front::Display {
            title: "psxrs test run check".to_owned(),
            icon_png: icon(),
            data_dir: shared,
            details: "test run check".to_owned(),
            backend: "shell".to_owned(),
        };
        front::run_with(&display, &mut Host::default(), Some(test)).expect("front");
    });
    let limit = Instant::now() + Duration::from_secs(30);
    while FRAMES() < 10 {
        assert!(Instant::now() < limit, "no frames");
        wait(50);
    }
    let hwnd = WINDOW.load(Ordering::Acquire) as HWND;
    let status = control("status");
    println!("{status}");
    for line in ["test_run_used 0", "test_run_audio silent", "fullscreen 0"] {
        assert!(status.contains(line), "{line}");
    }
    assert!(status.contains("focused 0") && status.contains("pads none"));
    assert!(control("focus").contains("focus is refused"));

    for key in [0x1b, 0x70, 0x72, 0x7a, 0x58] {
        post(hwnd, WM_KEYDOWN, key); // Escape, F1, F3, F11, X
        post(hwnd, WM_KEYUP, key);
    }
    post(hwnd, WM_LBUTTONDOWN, 1);
    post(hwnd, WM_NCLBUTTONDOWN, HTCAPTION as usize);
    post(hwnd, WM_SYSCOMMAND, SC_MINIMIZE as usize);
    post(hwnd, WM_SYSCOMMAND, SC_MAXIMIZE as usize);
    wait(300);
    let status = control("status");
    for line in ["test_run_used 9", "captures 0", "input_events 0"] {
        assert!(status.contains(line), "{line}: {status}");
    }
    assert_eq!(KEYS.load(Ordering::Acquire), 0);
    // SAFETY: the window is this process's own; the messages and calls carry no pointer.
    unsafe {
        let answer = SendMessageW(hwnd, WM_MOUSEACTIVATE, hwnd as usize, 0);
        assert_eq!(answer, MA_NOACTIVATE as isize);
        assert_eq!((IsIconic(hwnd), IsZoomed(hwnd)), (0, 0));
    }
    control("press Cross~0.1");
    wait(300);
    assert_eq!(PRESSES.load(Ordering::Acquire), 2, "pressed and released");
    sticks_and_triggers();

    let cover = cover(hwnd);
    let flags = SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE;
    // SAFETY: the window is this process's own; asks for it to be raised without activation.
    unsafe { SetWindowPos(hwnd, HWND_TOP, 0, 0, 0, 0, flags) };
    assert!(is_above(cover, hwnd), "it stays behind");
    frames_go_on(&folder, "covered-printwindow");
    VIDEO.store(true, Ordering::Release);
    frames_go_on(&folder, "covered-frame");
    // SAFETY: the window is this process's own; this minimise activates no window.
    unsafe { ShowWindowAsync(hwnd, SW_SHOWMINNOACTIVE) };
    wait(700);
    // SAFETY: a plain query of this process's own window.
    assert_eq!(unsafe { IsIconic(hwnd) }, 0, "the minimise is undone");
    frames_go_on(&folder, "after-minimise");
    assert!(is_above(cover, hwnd), "and it is still behind");
    let library: Vec<u16> = "xinput1_4.dll\0".encode_utf16().collect();
    // SAFETY: the name ends in NUL; the call loads nothing.
    assert!(unsafe { GetModuleHandleW(library.as_ptr()) }.is_null());

    STOP.store(true, Ordering::Release);
    assert!(control("quit").contains("quitting"));
    window.join().expect("window thread");
    // SAFETY: the cover is this thread's own window.
    unsafe { DestroyWindow(cover) };
    let kept = std::fs::read_to_string(&settings).expect("settings");
    assert_eq!(kept, SETTINGS, "the shared settings did not change");
    assert!(folder.join("psxrs.ini").is_file());
    wait(300);
    assert_eq!(foreground(), before);
}
