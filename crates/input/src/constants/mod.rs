pub const KEYBOARD: &str = "keyboard";
pub const CONTROL: &str = "control";
pub const CENTRE: u8 = 128;
pub const AXIS_MAX: u8 = 255;
/// A physical stick's dead zone, as nxrs reads every pad (`input/xinput.rs::dz`, `sony.rs::axis`):
/// a deflection under 7000 of 32767 reads as the centre. XInput's sticks are 16-bit; a Sony
/// report's 8-bit stick is inside it when it is at most 27 from the centre.
pub const STICK_DEAD_ZONE: i16 = 7000;
pub const REPORT_DEAD_ZONE: u8 = 27;
/// DualSense firmware feature report: its id, the update version's offset, and the first update
/// whose motors take "compatible vibration 2" (2.21); the Edge always does (nxrs `sony.rs`).
pub const FIRMWARE_REPORT: u8 = 0x20;
pub const FIRMWARE_VERSION_AT: usize = 44;
/// The longest firmware report read, whatever length the pad declares (nxrs clamps the same).
pub const FIRMWARE_REPORT_MOST: usize = 80;
pub const FIRMWARE_VIBRATION_V2: u16 = 0x0215;
pub const DUALSENSE_EDGE: u16 = 0x0df2;
