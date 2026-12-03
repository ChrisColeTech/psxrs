//! The run's GPU: created on the first graphics call (a run that never opens its video output
//! needs no device), inside the player's window when the player passed one
//! (`PSXRS_FRONT_WINDOW`), with the first flips written as PNG files when `PSXRS_X6_FRAME_DUMP`
//! names a folder.

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use os::{CommandBuffer, GraphicsEvent, GraphicsHost, GuestAccess, RegistryError, Surface};

use super::graphics_rate::{Kind, measure, measure_when};
use crate::constants::play;

pub struct Graphics {
    window: Option<isize>,
    host: OnceLock<Result<gpu::Host, String>>,
    submits: AtomicU32,
    /// Orders lazy device construction against close, including a close before the first flip.
    closing: Mutex<bool>,
}

pub fn create(window: Option<isize>) -> Arc<Graphics> {
    Arc::new(Graphics {
        window,
        host: OnceLock::new(),
        submits: AtomicU32::new(0),
        closing: Mutex::new(false),
    })
}

impl Graphics {
    /// Called off the window thread; HWND stays live until this returns successfully.
    pub fn close_window(&self) -> Result<(), String> {
        let mut closing = self.closing.lock().map_err(|e| e.to_string())?;
        *closing = true;
        if let Some(Ok(host)) = self.host.get() {
            host.close_window().map_err(|error| error.to_string())?;
        }
        Ok(())
    }
    /// With `PSXRS_X6_SUBMIT_DUMP`: each draw command buffer's bytes as
    /// `submit-<n>-<index>.bin` in that folder, written before anything executes.
    fn dump(
        &self,
        buffers: &[(CommandBuffer, CommandBuffer)],
        memory: &dyn GuestAccess,
    ) -> Result<(), RegistryError> {
        let submit = self.submits.fetch_add(1, Ordering::Relaxed);
        let Some(folder) = std::env::var_os(play::SUBMIT_DUMP_ENV) else {
            return Ok(());
        };
        let folder = std::path::PathBuf::from(folder);
        let failed = |error: std::io::Error| {
            RegistryError::new(
                "gpu",
                "submit dump",
                format!("{}: {error}", folder.display()),
            )
        };
        std::fs::create_dir_all(&folder).map_err(failed)?;
        for (index, (draw, _)) in buffers.iter().enumerate() {
            let mut bytes = vec![0u8; draw.bytes as usize];
            memory.read(draw.address, &mut bytes)?;
            let name = format!("submit-{submit:04}-{index}.bin");
            std::fs::write(folder.join(name), bytes).map_err(failed)?;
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
        host.map_or(0, gpu::Host::frames_shown)
    }

    /// Whether the run's swapchain covers what its window paints; waits for nothing.
    pub fn covers_window(&self) -> bool {
        let host = self.host.get().and_then(|host| host.as_ref().ok());
        host.is_some_and(gpu::Host::covers_window)
    }

    /// Shows the window's painted panel over the last frame (`gpu::Host::show_panel`).
    pub fn show_panel(&self, width: u32, height: u32, bgra: &[u8]) -> Result<bool, String> {
        let host = self.host.get().and_then(|host| host.as_ref().ok());
        let host = host.ok_or("there is no graphics device")?;
        host.show_panel(width, height, bgra)
            .map_err(|error| error.to_string())
    }

    fn host(&self) -> Result<&gpu::Host, RegistryError> {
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
                };
                let host = gpu::Host::create(options).map_err(|error| error.to_string())?;
                eprintln!(
                    "graphics: {}",
                    host.describe().map_err(|error| error.to_string())?
                );
                Ok(host)
            })
            .as_ref()
            .map_err(|error| RegistryError::new("gpu", "device", error.clone()))
    }
}

/// The PS5's queue draws on the same device, also made when it is first needed.
impl gpu::HostSource for Graphics {
    fn host(&self) -> Result<&gpu::Host, RegistryError> {
        Graphics::host(self)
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
        let host = self.host()?;
        measure(Kind::Flip, || host.present(surface, memory))
    }

    fn present_rendered(&self, surface: &Surface) -> Result<bool, RegistryError> {
        let host = self.host()?;
        // When it shows nothing, the flip goes on to `present`, which counts it.
        let counted = |shown: &Result<bool, RegistryError>| *shown == Ok(true);
        measure_when(Kind::Flip, || host.present_rendered(surface), counted)
    }

    fn submit(
        &self,
        buffers: &[(CommandBuffer, CommandBuffer)],
        memory: &dyn GuestAccess,
    ) -> Result<Vec<GraphicsEvent>, RegistryError> {
        let host = self.host()?;
        self.dump(buffers, memory)?;
        measure(Kind::Submit, || host.submit(buffers, memory))
    }

    fn execute(&self, words: &[u32], memory: &dyn GuestAccess) -> Result<(), RegistryError> {
        self.host()?.execute(words, memory)
    }

    fn frame_done(&self) -> Result<(), RegistryError> {
        self.host()?.frame_done()
    }
}

#[cfg(test)]
mod close_tests {
    use super::*;
    #[test]
    fn closing_before_first_graphics_call_never_creates_a_device_or_surface() {
        let graphics = create(Some(-1));
        graphics.close_window().unwrap();
        assert_eq!(graphics.host().err().unwrap().kind, os::LIFECYCLE_STOP);
        assert!(graphics.host.get().is_none());
        graphics.close_window().unwrap();
    }

    #[test]
    fn poisoned_graphics_lifecycle_lock_is_not_requested_close() {
        let graphics = create(Some(-1));
        let poisoned = graphics.clone();
        assert!(
            std::thread::spawn(move || {
                let _held = poisoned.closing.lock().unwrap();
                panic!("injected lifecycle poison");
            })
            .join()
            .is_err()
        );
        assert_eq!(graphics.host().err().unwrap().kind, "gpu");
        assert!(graphics.close_window().is_err());
        assert!(graphics.host.get().is_none());
    }
}
