//! The run's GPU: created on the first graphics call (a run that never opens its video output
//! needs no device), inside the player's window when the player passed one
//! (`PSXRS_FRONT_WINDOW`), with the first flips written as PNG files when `PSXRS_X6_FRAME_DUMP`
//! names a folder.

use std::sync::atomic::AtomicU32;
use std::sync::{Arc, Mutex, OnceLock};

use os::{CommandBuffer, GraphicsEvent, GraphicsHost, GuestAccess, RegistryError, Surface};

use crate::constants::play;
mod close_stop;
mod diagnostics;
mod host_calls;
mod queue;

pub struct Graphics {
    window: Option<isize>,
    host: OnceLock<Result<Arc<gpu::Host>, String>>,
    submits: AtomicU32,
    pacing: Arc<gpu::Pacer>,
    /// Orders lazy device construction against close, including a close before the first flip.
    closing: Mutex<bool>,
    close_stop: close_stop::CloseStop,
    queue: queue::Queue,
    /// The title's pipeline-cache file (docs/12 F9), when the run has a package.
    pipeline_cache: Option<std::path::PathBuf>,
    /// The run is a PS4 title's (`gpu::HostOptions::ps4`), set before the device is made.
    ps4: std::sync::atomic::AtomicBool,
}

pub fn create(window: Option<isize>) -> Arc<Graphics> {
    create_kept(window, None)
}

/// As `create`, keeping the device's pipeline cache in `pipeline_cache` across runs.
pub fn create_kept(
    window: Option<isize>,
    pipeline_cache: Option<std::path::PathBuf>,
) -> Arc<Graphics> {
    Arc::new(Graphics {
        window,
        host: OnceLock::new(),
        submits: AtomicU32::new(0),
        pacing: Arc::new(gpu::Pacer::default()),
        closing: Mutex::new(false),
        close_stop: close_stop::CloseStop::default(),
        queue: queue::Queue::default(),
        pipeline_cache,
        ps4: std::sync::atomic::AtomicBool::new(false),
    })
}

impl Graphics {
    /// The guest memory queued work reads (`queue.rs`): the registry's own.
    pub fn attach_memory(&self, memory: Arc<dyn GuestAccess>) {
        self.queue.attach_memory(memory);
    }

    /// Waits for what was queued before, when the caller isn't the command thread: for a call
    /// that must see the GPU's work done, as it was when submits ran at once.
    pub(super) fn settled(&self) -> Result<(), RegistryError> {
        match self.queue.other_thread() {
            Some(thread) => thread.drain(),
            None => Ok(()),
        }
    }

    /// Called off the window thread; HWND stays live until this returns successfully. The
    /// registry must see the stop before either a device lookup or a queue waiter can be
    /// answered closed: that answer alone can make main send DONE. Never hold `closing`
    /// across the stop callback or queue join: a running job can ask for the device.
    pub fn close_window(&self) -> Result<(), String> {
        self.close_stop.close();
        *self.closing.lock().map_err(|e| e.to_string())? = true;
        self.queue.stop();
        if let Some(Ok(host)) = self.host.get() {
            host.close_window().map_err(|error| error.to_string())?;
        }
        Ok(())
    }

    /// The frame the run last presented (width, height, B, G, R, A bytes), once it has one.
    pub fn last_frame(&self) -> Option<(u32, u32, Vec<u8>)> {
        self.host.get()?.as_ref().ok()?.last_frame()
    }

    /// The frames the run has shown in its window; waits for nothing.
    pub fn frames_shown(&self) -> u64 {
        let host = self.host.get().and_then(|host| host.as_ref().ok());
        host.map_or(0, |host| host.frames_shown())
    }

    /// Whether the run's swapchain covers what its window paints; waits for nothing.
    pub fn covers_window(&self) -> bool {
        let host = self.host.get().and_then(|host| host.as_ref().ok());
        host.is_some_and(|host| host.covers_window())
    }

    /// Shows the window's painted panel over the last frame (`gpu::Host::show_panel`).
    pub fn show_panel(&self, width: u32, height: u32, bgra: &[u8]) -> Result<bool, String> {
        let host = self.host.get().and_then(|host| host.as_ref().ok());
        let host = host.ok_or("there is no graphics device")?;
        host.show_panel(width, height, bgra)
            .map_err(|error| error.to_string())
    }

    fn host(&self) -> Result<&Arc<gpu::Host>, RegistryError> {
        let closed = || RegistryError::new(os::LIFECYCLE_STOP, "device", "presentation is closed");
        let closing = self
            .closing
            .lock()
            .map_err(|error| RegistryError::new("gpu", "device", error.to_string()))?;
        if *closing {
            return Err(closed());
        }
        self.host
            .get_or_init(|| {
                let options = gpu::HostOptions {
                    window: self.window,
                    frame_dump: std::env::var_os(play::FRAME_DUMP_ENV).map(Into::into),
                    pipeline_cache: self.pipeline_cache.clone(),
                    ps4: self.ps4.load(std::sync::atomic::Ordering::Relaxed),
                };
                let host = gpu::Host::create_with_pacer(options, self.pacing.clone())
                    .map_err(|error| error.to_string())?;
                eprintln!(
                    "graphics: {}",
                    host.describe().map_err(|error| error.to_string())?
                );
                Ok(Arc::new(host))
            })
            .as_ref()
            .map_err(|error| RegistryError::new("gpu", "device", error.clone()))
    }
}

/// The PS5's queue draws on the same device, also made when it is first needed.
impl gpu::HostSource for Graphics {
    fn host(&self) -> Result<&gpu::Host, RegistryError> {
        Graphics::host(self).map(|host| &**host)
    }

    fn commands(&self) -> Result<Option<&gpu::CommandThread>, RegistryError> {
        Ok(self.queue.active()?.map(|active| active.thread))
    }
}

impl GraphicsHost for Graphics {
    fn register_surface(&self, surface: &Surface) -> Result<(), RegistryError> {
        self.host()?.register_surface(surface)
    }

    fn present(
        &self,
        surface: Option<&Surface>,
        memory: &dyn GuestAccess,
    ) -> Result<(), RegistryError> {
        host_calls::present(self, surface, memory)
    }

    fn present_then(
        &self,
        surface: Option<&Surface>,
        memory: &dyn GuestAccess,
        then: os::Presented,
    ) -> Result<(), RegistryError> {
        host_calls::present_then(self, surface, memory, then)
    }

    fn present_rendered(&self, surface: &Surface) -> Result<bool, RegistryError> {
        host_calls::present_rendered(self, surface)
    }

    fn attach_events(&self, events: os::GraphicsEvents) {
        self.queue.attach_events(events);
    }

    fn submit(
        &self,
        buffers: &[(CommandBuffer, CommandBuffer)],
        memory: &dyn GuestAccess,
    ) -> Result<Vec<GraphicsEvent>, RegistryError> {
        host_calls::submit(self, buffers, memory)
    }

    fn execute(&self, words: &[u32], memory: &dyn GuestAccess) -> Result<(), RegistryError> {
        host_calls::execute(self, words, memory)
    }

    fn frame_done(&self) -> Result<(), RegistryError> {
        host_calls::frame_done(self)
    }
}

#[cfg(test)]
#[path = "tests/graphics_close.rs"]
mod close_tests;
