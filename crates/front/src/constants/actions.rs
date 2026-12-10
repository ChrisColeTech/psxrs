pub const REPEAT_BIT: isize = 1 << 30;
pub const HELP_CLASS: &str = "PsxrsControls";
pub const HELP_TITLE: &str = "psxrs — Controls";
pub const HELP_WIDTH: i32 = 660;
pub const HELP_HEIGHT: i32 = 580;
pub const BASE_DPI: i32 = 96;
pub const HELP_CLOSED: u32 = 0x8002;
pub const FOCUS_SYNC: u32 = 0x8003;
pub const HELP_ERROR: &str = "error: could not create Controls window";
pub const HELP_OPEN: &str = "Controls opened; game input shielded";
pub const HELP_CLOSE: &str = "Controls closed";
pub const CHEATS_UNAVAILABLE: &str = "error: F6 cheats unavailable: cheat VM not implemented";
pub const RECORD_UNAVAILABLE: &str = "error: F7 recording unavailable: encoder not implemented";
pub const CAP_UNAVAILABLE: &str = "host frame cap unavailable: no runtime presenter";
/// The Controls (help) window is a Win32-only panel today; the macOS one lands with input (M4).
pub const HELP_MACOS: &str = "error: Controls window unavailable on macOS: it lands with input";
/// None presented yet, or the presenter stayed busy past the capture's patience (a long
/// submission holds it); the harness asks again while the game's frames advance.
pub const NO_FRAME: &str = "game capture unavailable: no retained game frame";
pub const BAD_SETTING: &str = "expected fps_limit 0|60 or fullscreen 0|1";
pub const TEST_UI: &str = "error: Controls window unavailable in isolated test-run";
pub const MODAL_INPUT: &str = "error: input shielded by Controls window";
pub const CAPTURE_DIR: &str = "captures";
pub const TEXT_SIZE: i32 = 18;
pub const WHEEL_UNITS: i32 = 120;
pub const WHEEL_LINES: i32 = 3;
pub const TEXT_MARGIN: i32 = 24;
pub const FONT_FACE: &str = "Segoe UI\0";
pub const FONT_WEIGHT: i32 = 400;
pub const INK: u32 = 0x002d2d2d;
pub const PAPER: u32 = 0x00f5f5f5;
pub const BAD_FRAME: &str = "invalid BGRA frame length";
pub const NO_PARENT: &str = "no parent directory";
pub const APPLIED_SAVED: &str = "applied and saved";
pub const SAVE_FAILED: &str = "applied, save failed";
pub const AFTER_HELP: &str = "; applies after Controls closes";
pub const SCREENSHOT: &str = "screenshot";
pub const FULLRES: &str = "fullres";
pub const WINDOW: &str = "window";
pub const DIAGNOSTICS: &str = "diagnostics";
pub const HELP_TEXT: &str = concat!(
    "psxrs Controls\n",
    "Scroll: wheel / arrows / PageUp / PageDown / Home / End\n\n",
    "F1  Controls (Esc / F1 / Backspace / X-close dismiss)\n",
    "F3  Retained game picture     F8  Full-resolution retained picture\n",
    "F4  Host cap 60 / off     F5  Runtime / GPU / input diagnostics\n",
    "F6  Cheats — unavailable (VM pending)\n",
    "F7  Recording — unavailable (encoder pending)\n",
    "F11 / Alt+Enter  Fullscreen     Esc in game  Quit\n\n",
    "Keyboard\nWASD  Left stick     IJKL  Right stick\n",
    "X / Space  Cross     Z  Circle     C  Square     V  Triangle\n",
    "Q / E  L1 / R1     1 / 3  L2 / R2\n",
    "Arrows  D-pad     Enter  Options     Backspace  Create\n\n",
    "DualSense, DualShock 4 and XInput pads are detected automatically.\n",
    "Game presentation continues while this page shields input.\n",
    "Action results appear in the game title, status and run.log.\n",
    "Pipe: controls, fullscreen 0|1, cap 0|60, diagnostics, shot [path]."
);
