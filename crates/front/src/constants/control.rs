pub const PIPE_PREFIX: &str = r"\\.\pipe\psxrs_ctl_";
pub const HELP: &str = "commands: status, focus, press <inputs>[~seconds], release <inputs>, \
     touch <x> <y> [seconds], capture|shot <path>, help, quit; inputs, joined with +: buttons \
     (Cross), a stick all the way (LUp, RLeft) or part way (L<x>/<y>, R<x>/<y>, -1 to 1, y up), \
     a trigger part way (L2:<n>, R2:<n>, above 0, up to 1); without ~seconds (30 at most) they \
     are held until they are released";
pub const BAD_BUTTON: &str = "unknown button";
pub const BAD_AXIS: &str = "bad stick or trigger value (L<x>/<y> and R<x>/<y> take -1 to 1, L2:<n> \
     and R2:<n> above 0 and up to 1)";
pub const AXIS_TWICE: &str = "given twice";
pub const BAD_PRESS: &str = "usage: press <input[+input...]>[~seconds]";
pub const BAD_RELEASE: &str = "usage: release <input[+input...]>";
pub const BAD_TOUCH: &str = "usage: touch <x> <y> [seconds]";
pub const BAD_CAPTURE: &str = "usage: capture <path>";
pub const UNKNOWN: &str = "unknown command";
pub const RUNTIME_UNAVAILABLE: &str = "unavailable: runtime is not active in shell backend";
