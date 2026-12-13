//! The Windows choice card, in logical pixels at the base DPI.
pub const CLASS: &str = "psxrs-choice";
pub const WIDTH: i32 = 440;
pub const LINE: i32 = 48;
pub const FONT: i32 = 20;
pub const MIN_WIDTH: i32 = 240;
pub const CONFIRM: &str = "Cross / X: Confirm";
pub const BACK: &str = "Cross / X: Confirm       Circle / Z: Back";
pub const FAILED: &str = "choice: could not display the requested choices";
pub const NO_PICTURE: &str = "choice: visible picture unavailable or changed";
pub const UNAVAILABLE: &str = "error: a choice is active";
pub const BACKGROUND: u32 = 0x00261c18;
pub const SELECTED: u32 = 0x00ffdf96;
pub const TEXT: u32 = 0x00fffafa;
