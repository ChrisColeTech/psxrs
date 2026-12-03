use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use os::{CommandBuffer, GraphicsEvent, GraphicsHost, GuestAccess, RegistryError, Surface};
use runtime_native::constants::access::{GRAPHICS, GRAPHICS_ENV};

pub(super) fn enabled() -> bool {
    std::env::var(GRAPHICS_ENV).as_deref() == Ok("1")
}

pub(super) fn factory(frame_dump: PathBuf) -> runtime_native::GraphicsFactory {
    Arc::new(move |_| {
        let failed = |error: gpu::Error| RegistryError::new(GRAPHICS, "device", error.to_string());
        let host = gpu::Host::create(gpu::HostOptions {
            window: None,
            frame_dump: Some(frame_dump.clone()),
        })
        .map_err(failed)?;
        eprintln!(
            "graphics backend=native: {}",
            host.describe().map_err(failed)?
        );
        Ok(Arc::new(Observed {
            host,
            flips: AtomicU64::new(0),
            submits: AtomicU64::new(0),
        }))
    })
}

struct Observed {
    host: gpu::Host,
    flips: AtomicU64,
    submits: AtomicU64,
}

impl GraphicsHost for Observed {
    fn register_surface(&self, surface: &Surface) -> Result<(), RegistryError> {
        self.host.register_surface(surface)
    }
    fn present(
        &self,
        surface: Option<&Surface>,
        memory: &dyn GuestAccess,
    ) -> Result<(), RegistryError> {
        self.host.present(surface, memory)?;
        let count = self.flips.fetch_add(1, Ordering::Relaxed) + 1;
        eprintln!("graphics backend=native flips={count} surface={surface:?}");
        Ok(())
    }
    fn submit(
        &self,
        buffers: &[(CommandBuffer, CommandBuffer)],
        memory: &dyn GuestAccess,
    ) -> Result<Vec<GraphicsEvent>, RegistryError> {
        let events = self.host.submit(buffers, memory)?;
        let count = self.submits.fetch_add(1, Ordering::Relaxed) + 1;
        eprintln!("graphics backend=native submits={count}");
        Ok(events)
    }
    fn execute(&self, words: &[u32], memory: &dyn GuestAccess) -> Result<(), RegistryError> {
        self.host.execute(words, memory)
    }
    fn frame_done(&self) -> Result<(), RegistryError> {
        self.host.frame_done()
    }
}
