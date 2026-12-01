//! What the quiet window tests share: they leave the owner's windows and titles alone.

use std::os::windows::process::CommandExt;
use std::time::Duration;

use windows_sys::Win32::UI::WindowsAndMessaging::GetForegroundWindow;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub fn wait(milliseconds: u64) {
    std::thread::sleep(Duration::from_millis(milliseconds));
}

pub fn foreground() -> isize {
    // SAFETY: a plain query.
    unsafe { GetForegroundWindow() as isize }
}

/// Whether a lifted title runs: the owner may be using it.
pub fn title_runs() -> bool {
    let output = std::process::Command::new("tasklist")
        .args(["/FI", "IMAGENAME eq lift-image.exe", "/NH"])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .expect("tasklist");
    let found = String::from_utf8_lossy(&output.stdout).contains("lift-image");
    found || !output.status.success()
}

/// Ends this process as soon as the foreground window is not `before`.
pub fn guard(before: isize) {
    std::thread::spawn(move || {
        loop {
            if foreground() != before {
                eprintln!("the foreground window changed: the test ends itself");
                std::process::exit(99);
            }
            wait(2);
        }
    });
}
