//! Host file names (docs/13 §4.6): the executable suffix and the lift outputs' names. Windows
//! names the lift image as the executable runner; elsewhere it is a dylib the player loads
//! (docs/13 §3.3), and there is no separate image process to name. The parts' `.dll` suffix is a
//! Windows linking constant (`split_link.rs`); the multi-dylib fallback that would need the
//! library suffix is deferred (M5b).

/// Executables' suffix: `.exe` on Windows, nothing elsewhere (`std::env::consts::EXE_SUFFIX`).
pub const EXE_SUFFIX: &str = std::env::consts::EXE_SUFFIX;

/// The compiled lift image: the executable runner on Windows, the dylib the player loads elsewhere.
#[cfg(windows)]
pub const IMAGE: &str = "lift-image.exe";
#[cfg(not(windows))]
pub const IMAGE: &str = "lift-image.dylib";

/// The headless runner, a copy of this program.
#[cfg(windows)]
pub const HEADLESS: &str = "psxrs-lift-run.exe";
#[cfg(not(windows))]
pub const HEADLESS: &str = "psxrs-lift-run";

/// The player's file name: this program under the game's name (`<name>[.exe]`), beside its package.
pub fn player(name: &str) -> String {
    format!("{name}{EXE_SUFFIX}")
}
