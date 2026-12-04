//! The per-game ini, rewritten small for psxrs rather than ported (docs/01-PLAN.md, 12.3: nxrs's config
//! carries Switch settings psxrs does not have). In P1 it holds the window size and the fullscreen flag.
//! Files are written through a sibling temporary file and rename, so an interrupted write cannot
//! leave a partial ini.

pub mod constants;
mod controls;
mod ini;
mod store;

pub use controls::Controls;
pub use ini::{Config, Error};
pub use store::inherit;
