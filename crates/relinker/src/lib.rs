//! Offline ELF and PRX to PE relinking for the secondary native backend.

pub mod constants;
mod decode;
mod error;
mod image;
mod imports;
mod input;
mod layout;
mod manifest;
mod model;
mod package_image;
mod pe;
mod red_zone;
mod relocation;
mod rewrite;
mod services;

pub use decode::plan_patches;
pub use error::RelinkError;
pub use image::{CodeExtent, ModuleInput, RelinkInput};
pub use input::load;
pub use manifest::{
    FallbackManifest, ImportPlan, ImportResolution, ModuleManifest, NativeManifest, PatchManifest,
};
pub use model::{PatchAction, PatchClass, PatchError, PatchRecord};
pub use package_image::{NativePackage, OutputFile, build};
pub use red_zone::{RedZoneAdjustment, RedZoneError, RedZonePlan, plan_red_zone};
pub use services::publish;
