//! The round-trip probes' images end with their test on every exit path. A failed round or a
//! watchdog leaves its run's image waiting, and a job object joined by the test does not hold it:
//! cargo's own job lets children break away silently. So a guard finds every `lift-image.exe`
//! started from the probe's package by its full path and ends it when the test ends, by return or
//! by panic; at a probe's end none may still be running.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};
use windows_sys::Win32::System::Threading::{
    OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE, PROCESS_TERMINATE,
    QueryFullProcessImageNameW, TerminateProcess, WaitForSingleObject,
};

/// The probes set process variables their images inherit (`PSXRS_LIFT_SYNC_HOST`,
/// `PSXRS_LIFT_GNM_HOST`, ...), so they hold this for their whole run: in a parallel test run they
/// take turns instead of changing each other's images. A failed probe's poison is not passed on.
pub(super) fn environment() -> std::sync::MutexGuard<'static, ()> {
    static ENVIRONMENT: std::sync::Mutex<()> = std::sync::Mutex::new(());
    ENVIRONMENT
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// How long a finished run's image may take to leave after `execute` returns.
const LEAVING: Duration = Duration::from_secs(5);

/// Ends the package's images when dropped.
pub(super) struct Reaper(PathBuf);

impl Drop for Reaper {
    fn drop(&mut self) {
        images(&self.0, true);
    }
}

/// The guard for the images of `package` (made before the first run).
pub(super) fn guard(package: &Path) -> Reaper {
    Reaper(package.to_path_buf())
}

/// No image of `package` is still running once the probe is done.
pub(super) fn none_left(package: &Path) {
    let started = Instant::now();
    while images(package, false) != 0 {
        let (shown, waited) = (package.display(), started.elapsed());
        assert!(waited < LEAVING, "an image of {shown} is still running");
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// The running images whose path ends in this package's folder and file (the temporary root's
/// own name, which holds the test's process id, then `package\lift-image.exe`); with `end`, each
/// is ended and waited for.
fn images(package: &Path, end: bool) -> usize {
    let parent = package.parent().and_then(Path::file_name);
    let root = parent.unwrap_or_default();
    let tail = format!("\\{}\\package\\lift-image.exe", root.to_string_lossy()).to_lowercase();
    // SAFETY: a process snapshot; the handle is checked and closed below.
    let snapshot = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
    if snapshot == INVALID_HANDLE_VALUE {
        return 0;
    }
    // SAFETY: PROCESSENTRY32W is plain data; dwSize is set before the first call.
    let mut entry: PROCESSENTRY32W = unsafe { std::mem::zeroed() };
    entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
    let mut found = 0;
    // SAFETY: `snapshot` is live and `entry` is sized.
    let mut more = unsafe { Process32FirstW(snapshot, &mut entry) } != 0;
    while more {
        if matches(entry.th32ProcessID, &tail, end) {
            found += 1;
        }
        // SAFETY: as above.
        more = unsafe { Process32NextW(snapshot, &mut entry) } != 0;
    }
    // SAFETY: `snapshot` was opened above.
    unsafe { CloseHandle(snapshot) };
    found
}

/// The guard ends a waiting image when its test panics (here a copy of `ping.exe` at an image's
/// path, as a failed round leaves its image), and then none is left.
#[test]
fn a_panicking_probe_leaves_no_image() {
    let root = std::env::temp_dir().join(format!("psxrs-reap-{}", std::process::id()));
    let package = root.join("package");
    std::fs::create_dir_all(&package).unwrap();
    let system = std::env::var_os("SystemRoot").map(PathBuf::from).unwrap();
    let image = package.join("lift-image.exe");
    std::fs::copy(system.join("System32/PING.EXE"), &image).unwrap();
    let mut child = std::process::Command::new(package.join("lift-image.exe"))
        .args(["-n", "60", "127.0.0.1"])
        .stdout(std::process::Stdio::null())
        .spawn()
        .unwrap();
    let panicked = std::panic::catch_unwind(|| {
        let _reaper = guard(&package);
        assert_eq!(images(&package, false), 1);
        panic!("a failed round");
    });
    assert!(panicked.is_err());
    none_left(&package);
    assert!(child.try_wait().unwrap().is_some(), "the image was ended");
    let _ = std::fs::remove_dir_all(&root);
}

/// Whether process `id`'s image path ends in `tail`; with `end`, it is ended and waited for.
fn matches(id: u32, tail: &str, end: bool) -> bool {
    let access = PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_TERMINATE | PROCESS_SYNCHRONIZE;
    // SAFETY: opening a process by id; a null handle (gone, or not ours to open) is skipped.
    let process = unsafe { OpenProcess(access, 0, id) };
    if process.is_null() {
        return false;
    }
    let mut path = [0u16; 1024];
    let mut length = path.len() as u32;
    // SAFETY: `process` is live and `path` holds `length` characters.
    let named = unsafe { QueryFullProcessImageNameW(process, 0, path.as_mut_ptr(), &mut length) };
    let name = String::from_utf16_lossy(&path[..length as usize]).to_lowercase();
    let ours = named != 0 && name.ends_with(tail);
    if ours && end {
        // SAFETY: `process` was opened with terminate and synchronize access.
        unsafe {
            TerminateProcess(process, 1);
            WaitForSingleObject(process, 5000);
        }
    }
    // SAFETY: `process` was opened above.
    unsafe { CloseHandle(process) };
    ours
}
