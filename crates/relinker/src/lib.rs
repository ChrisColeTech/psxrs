//! Offline x86-64 census and rewrite planning for the run-in-place backend. This crate only plans
//! synthetic sites in W-R0; mapping games and applying patches belong to later waves.

pub mod constants;
mod decode;
mod model;
mod red_zone;

pub use decode::plan_patches;
pub use model::{PatchAction, PatchClass, PatchError, PatchRecord};
pub use red_zone::{RedZoneAdjustment, RedZoneError, RedZonePlan, plan_red_zone};
