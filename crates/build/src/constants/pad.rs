//! The `show` verb's pad line: the pad as a title would read it through `libScePad`.

pub const LIBRARY: &str = "libScePad";
pub const INIT: &str = "hv1luiJrqQM";
pub const OPEN: &str = "xk0AcarP3V4";
pub const READ_STATE: &str = "YndgXqQVV7c";
/// The user the shell's pad is opened for (any signed-in user; -1 is "no user").
pub const USER: u64 = 1;
/// The standard pad port.
pub const PORT_STANDARD: u64 = 0;
/// `ScePadData`'s size and the fields the line shows.
pub const DATA_BYTES: usize = 120;
pub const TOUCH_COUNT: usize = 52;
pub const TOUCH_FIRST: usize = 60;

pub const LINE: &str = "Pad as a title reads it: buttons 0x{buttons}, left stick {lx},{ly}, \
                        right stick {rx},{ry}, L2 {l2}, R2 {r2}, touch {touch}";
pub const NO_TOUCH: &str = "none";
pub const UNREADABLE: &str = "Pad: the read failed:";
