//! Host input for the console-neutral shell: keyboard, XInput, DualSense and DualShock 4.

pub mod constants;
pub mod formats;
pub mod model;
pub mod services;

pub use model::{Axes, Button, Event, Motion, Output};
pub use services::Monitor;
