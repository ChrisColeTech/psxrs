//! Offline ELF and PRX to PE relinking for the secondary native backend.

pub mod arm64;
mod block;
pub mod constants;
mod decode;
mod error;
mod fixture_code;
mod fixture_emit;
mod fixture_pe;
mod image;
mod imports;
mod input;
mod late;
mod layout;
mod lower;
mod manifest;
mod manifest_exports;
mod model;
mod package_fixture;
mod package_image;
mod package_ranges;
mod pe;
mod plain_exports;
mod red_zone;
mod relocation;
mod relocation_value;
mod rewrite;
mod rewrite_record;
mod rewrite_reserve;
mod rewrite_thunks;
mod services;
mod sse4a;
mod startup_manifest;

pub use decode::plan_patches;
pub use error::RelinkError;
pub use fixture_pe::write as synthetic_trace_pe;
pub use image::{CodeExtent, ModuleInput, RelinkInput};
pub use input::load;
pub use manifest::{
    BoundaryManifest, EhManifest, ExportManifest, FallbackManifest, GuestSpace, ImportPlan,
    ImportResolution, LateManifest, ModuleManifest, NativeManifest, PatchManifest, RuntimeHooks,
    SegmentManifest, TlsManifest,
};
pub use model::{PatchAction, PatchClass, PatchError, PatchRecord};
pub use package_fixture::build_trace_fixture;
pub use package_image::build_lift;
pub use package_image::{NativePackage, OutputFile, build};
pub use red_zone::{RedZoneAdjustment, RedZoneError, RedZonePlan, plan_red_zone};
pub use services::publish;
