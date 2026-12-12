#[path = "../../../../src/services/platform/compute.rs"]
mod compute;
#[allow(dead_code)]
#[path = "../../../../src/services/platform/compute_images.rs"]
mod compute_images;
#[path = "../../../../src/services/platform/compute_objects.rs"]
mod compute_objects;
#[path = "../../../../src/services/platform/context.rs"]
mod context;
#[path = "../../../../src/services/platform/context_memory.rs"]
mod context_memory;
#[path = "../../../../src/services/platform/depth_clamp.rs"]
mod depth_clamp;
#[path = "../../../../src/services/platform/device.rs"]
mod device;
#[path = "../../../../src/services/platform/device_extensions.rs"]
mod device_extensions;
#[path = "../../../../src/services/platform/device_fault.rs"]
mod device_fault;
#[path = "../../../../src/services/platform/device_features.rs"]
mod device_features;
#[path = "../../../../src/services/platform/device_name.rs"]
mod device_name;
#[path = "../../../../src/services/platform/device_order.rs"]
mod device_order;
#[path = "../../../../src/services/platform/driver_settings.rs"]
mod driver_settings;
#[path = "../../../../src/services/platform/extras.rs"]
mod extras;
#[path = "../../../../src/services/platform/in_flight.rs"]
mod in_flight;
#[path = "../../../../src/services/platform/loader.rs"]
mod loader;
#[path = "../../../../src/services/platform/mesh.rs"]
mod mesh;
#[path = "../../../../src/services/platform/patched_driver.rs"]
mod patched_driver;
// Only draws keep tables.
#[allow(dead_code)]
#[path = "../../../../src/services/platform/table_limits.rs"]
mod table_limits;
// Only the guest-memory tests read by address.
#[allow(dead_code)]
#[path = "../../../../src/services/platform/guest_import_calls.rs"]
mod guest_import_calls;
#[allow(dead_code)]
#[path = "../../../../src/services/platform/guest_imports.rs"]
mod guest_imports;
#[allow(dead_code)]
#[path = "../../../../src/services/platform/guest_map_buffer.rs"]
mod guest_map_buffer;
#[cfg(windows)]
#[allow(dead_code)]
#[path = "../../../../src/services/platform/owned_sections.rs"]
mod owned_sections;
#[path = "../../../../src/services/platform/pipeline_cache.rs"]
mod pipeline_cache;
#[path = "../../../../src/services/platform/present_support.rs"]
mod present_support;
#[path = "../../../../src/services/platform/queue.rs"]
mod queue;
#[path = "../../../../src/services/platform/subgroups.rs"]
mod subgroups;
// It also names images, which no test here uses.
#[allow(unused_imports)]
#[path = "../../../../src/services/platform/resources/mod.rs"]
mod resources;

pub(crate) use compute::{Binding, Compute, Kind};
pub(crate) use context::Context;
#[allow(unused_imports)]
pub(crate) use guest_imports::GuestImports;
#[cfg(windows)]
#[allow(unused_imports)]
pub(crate) use owned_sections::OwnedSections;
