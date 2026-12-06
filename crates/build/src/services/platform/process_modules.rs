//! The modules (DLLs and the executable) loaded in a process, with where each lies, so that a
//! sampled RIP outside the lifted image can be named by its module (`PSXRS_LIFT_SAMPLE`).

use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, MODULEENTRY32W, Module32FirstW, Module32NextW, TH32CS_SNAPMODULE,
};

/// One loaded module: its first byte, its size, its file name and its file's path.
pub struct LoadedModule {
    pub base: u64,
    pub bytes: u64,
    pub name: String,
    pub path: String,
}

/// A UTF-16 field up to its terminating zero.
fn text(units: &[u16]) -> String {
    let length = units.iter().position(|unit| *unit == 0);
    String::from_utf16_lossy(&units[..length.unwrap_or(units.len())])
}

/// Every module loaded in process `pid` now.
pub fn modules_of(pid: u32) -> Result<Vec<LoadedModule>, String> {
    // SAFETY: plain call; the result is checked.
    let snapshot = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPMODULE, pid) };
    if snapshot == INVALID_HANDLE_VALUE {
        let error = std::io::Error::last_os_error();
        return Err(format!(
            "CreateToolhelp32Snapshot modules of {pid}: {error}"
        ));
    }
    // SAFETY: MODULEENTRY32W is plain data; its size field is set before use.
    let mut entry: MODULEENTRY32W = unsafe { std::mem::zeroed() };
    entry.dwSize = std::mem::size_of::<MODULEENTRY32W>() as u32;
    let mut found = Vec::new();
    // SAFETY: `snapshot` is live and `entry` is writable with its size set.
    let mut more = unsafe { Module32FirstW(snapshot, &mut entry) } != 0;
    while more {
        found.push(LoadedModule {
            base: entry.modBaseAddr as u64,
            bytes: u64::from(entry.modBaseSize),
            name: text(&entry.szModule),
            path: text(&entry.szExePath),
        });
        // SAFETY: as for `Module32FirstW`.
        more = unsafe { Module32NextW(snapshot, &mut entry) } != 0;
    }
    // SAFETY: the snapshot is closed once.
    unsafe { CloseHandle(snapshot) };
    Ok(found)
}

#[cfg(test)]
#[path = "tests/process_modules.rs"]
mod tests;
