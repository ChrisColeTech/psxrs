#[path = "../../../src/services/platform/context.rs"]
mod context;
#[path = "../../../src/services/platform/render/mod.rs"]
mod render;
#[path = "../../../src/services/platform/resources/mod.rs"]
mod resources;

pub(crate) use context::Context;
pub(crate) use render::RenderDevice;
