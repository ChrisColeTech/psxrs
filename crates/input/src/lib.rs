//! Host input for the console-neutral shell: keyboard, XInput, DualSense and DualShock 4.

pub mod formats;
pub mod model;
pub mod services;

pub use model::{Button, Event};
pub use services::Monitor;
