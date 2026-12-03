//! Device creation is deferred until the session has claimed its identity mappings.
use std::sync::Arc;

use os::{GraphicsHost, GuestAccess, KernelServices, Registry, RegistryError};

/// A frontend may capture its window/sink here; the headless runner supplies gpu::Host.
pub type GraphicsFactory =
    Arc<dyn Fn(Arc<dyn GuestAccess>) -> Result<Arc<dyn GraphicsHost>, RegistryError> + Send + Sync>;

#[derive(Clone)]
pub(crate) struct GraphicsSetup {
    pub kernel: KernelServices,
    pub factory: GraphicsFactory,
}

impl GraphicsSetup {
    pub(crate) fn register(
        &self,
        registry: &mut Registry,
        memory: Arc<dyn GuestAccess>,
        parameters: Option<u64>,
    ) -> Result<(), RegistryError> {
        let host = (self.factory)(memory.clone())?;
        let video = os::register_video_out(registry, &self.kernel, host, memory)?;
        let driver = os::register_gnm_driver(registry, &self.kernel)?;
        os::register_gnm_submit(registry, &driver, &video, parameters)
    }
}
