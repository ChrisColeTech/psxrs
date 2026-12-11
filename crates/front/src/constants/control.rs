pub const PIPE_PREFIX: &str = r"\\.\pipe\psxrs_ctl_";
/// There is no control pipe on this host yet: the socket lands with the macOS window backend.
pub const NO_PIPE: &str = "no control pipe: only the Windows named pipe exists";
pub const INVALID_REPLY: &str = "error: host produced an empty or invalid control reply";
pub const REPLY_IO: &str = "control pipe reply";
pub const HELP: &str = "commands: status, focus, press <inputs>[~seconds], release <inputs>, \
     key <key>[~seconds], unkey <key> (the keyboard: a letter or digit, space, return, \
     backspace, up, down, left, right), \
     motion <ax> <ay> <az> <wx> <wy> <wz> (a sensor reading: G, radians a second), \
     touch <x> <y> [seconds], capture <path>, shot [path] (window), \
     game-shot|fullres [path] (retained game), controls, cap 0|60, fullscreen 0|1, \
     get <fps_limit|fullscreen>, set <fps_limit|fullscreen> <value>, diagnostics, \
     cheats|record (unavailable), help, quit; inputs, joined with +: buttons \
     (Cross), a stick all the way (LUp, RLeft) or part way (L<x>/<y>, R<x>/<y>, -1 to 1, y up), \
     a trigger part way (L2:<n>, R2:<n>, above 0, up to 1); without ~seconds (30 at most) they \
     are held until they are released";
pub const BAD_BUTTON: &str = "unknown button";
pub const BAD_AXIS: &str = "bad stick or trigger value (L<x>/<y> and R<x>/<y> take -1 to 1, L2:<n> \
     and R2:<n> above 0 and up to 1)";
pub const AXIS_TWICE: &str = "given twice";
pub const BAD_PRESS: &str = "usage: press <input[+input...]>[~seconds]";
pub const BAD_KEY: &str = "usage: key <key>[~seconds] or unkey <key>, a key that drives the pad";
/// The motion sensors' own ranges: a DualShock 4's accelerometer reads ±4 G, its gyroscope
/// ±2000°/s (35 radians a second).
pub const MOST_G: f32 = 4.0;
pub const MOST_TURN: f32 = 35.0;
pub const BAD_MOTION: &str = "usage: motion <ax> <ay> <az> <wx> <wy> <wz> (G, radians a second)";
pub const BAD_RELEASE: &str = "usage: release <input[+input...]>";
pub const BAD_TOUCH: &str = "usage: touch <x> <y> [seconds]";
pub const BAD_CAPTURE: &str = "usage: capture <path>";
pub const UNKNOWN: &str = "unknown command";
pub const RUNTIME_UNAVAILABLE: &str =
    "unavailable: this diagnostic command is not connected; use diagnostics";
