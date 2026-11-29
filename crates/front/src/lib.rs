//! The psxrs front end: a Win32 window, a log file, the ini settings and the capture path.
//!
//! Written new for psxrs (owner decision, docs/01-PLAN.md, 12.5): nxrs's front end is the behavioural
//! reference, not code to carve down — its window and lib are tied to the Switch OS layer psxrs does not
//! have. Kept behaviours: the Win32 window and message loop, DPI handling, title and icon, F11 and
//! Alt+Enter fullscreen, Escape and close, the log file beside the game's data folder.
//!
//! Boundary: everything above `services/platform` talks to the window through the `FrontHost` trait, so
//! nothing here names a console. P1 opens the window with a game's title and icon; input, the control
//! pipe, metrics and capture arrive with later slices (docs/01-PLAN.md).

pub mod model;

pub use model::FrontHost;
