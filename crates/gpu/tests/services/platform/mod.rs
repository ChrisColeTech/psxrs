#[path = "../../../src/services/platform/context.rs"]
mod context;
#[path = "../../../src/services/platform/context_memory.rs"]
mod context_memory;
#[path = "../../../src/services/platform/depth_clamp.rs"]
mod depth_clamp;
#[path = "../../../src/services/platform/device_features.rs"]
mod device_features;
#[path = "../../../src/services/platform/device_name.rs"]
mod device_name;
#[path = "../../../src/services/platform/device_order.rs"]
mod device_order;
#[path = "../../../src/services/platform/pipeline_cache.rs"]
mod pipeline_cache;
#[path = "../../../src/services/platform/present_support.rs"]
mod present_support;
#[path = "../../../src/services/platform/queue.rs"]
mod queue;
#[path = "../../../src/services/platform/render/mod.rs"]
mod render;
#[path = "../../../src/services/platform/resources/mod.rs"]
mod resources;

pub(crate) use context::Context;
pub(crate) use render::{KeptTexture, RenderDevice};
