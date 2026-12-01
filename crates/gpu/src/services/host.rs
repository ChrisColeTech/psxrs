//! The GPU stack as the system libraries see it: `os::GraphicsHost` over the presenter and the
//! command executor. One lock orders everything the device does.

use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

use os::{CommandBuffer, GraphicsEvent, GraphicsHost, GuestAccess, RegistryError, Surface};

use super::executor::Executor;
use super::frame_dump;
use super::phases::{Phase, timed};
use super::platform::Presenter;
use super::renderer::DeviceRenderer;
use crate::constants::HOST;
use crate::model::{DisplayFormat, Error, SurfaceShape};

/// How a run shows its frames.
#[derive(Clone, Debug, Default)]
pub struct HostOptions {
    /// The player's window handle; `None` runs without a window.
    pub window: Option<isize>,
    /// A folder that receives the first flips as PNG files.
    pub frame_dump: Option<PathBuf>,
}

/// Locks are taken in the order executor, renderer, presenter; whoever uses the device's
/// queue holds the presenter's.
pub struct Host {
    presenter: Mutex<Presenter>,
    executor: Mutex<Executor>,
    renderer: Mutex<DeviceRenderer>,
    pub(super) frame_dump: Option<PathBuf>,
    pub(super) flips: AtomicU64,
    pub(super) shown: super::shown::Shown,
    pub(super) submits: AtomicU64,
}

impl Host {
    pub fn create(options: HostOptions) -> Result<Self, Error> {
        let presenter = Presenter::create(options.window)?;
        let renderer = DeviceRenderer::create(presenter.context())?;
        Ok(Self {
            shown: presenter.shown.clone(),
            presenter: Mutex::new(presenter),
            executor: Mutex::new(Executor::new()?),
            renderer: Mutex::new(renderer),
            frame_dump: options.frame_dump,
            flips: AtomicU64::new(0),
            submits: AtomicU64::new(0),
        })
    }

    pub(super) fn executor(&self) -> Result<std::sync::MutexGuard<'_, Executor>, Error> {
        self.executor
            .lock()
            .map_err(|_| Error::Driver("the executor lock is poisoned".into()))
    }

    /// The device's name and whether frames reach a window, for the run's log.
    pub fn describe(&self) -> Result<String, Error> {
        let presenter = self.lock()?;
        let shown = if presenter.has_window() {
            "frames are shown in the player's window"
        } else {
            "no window was given: flips are executed and counted, not shown"
        };
        Ok(format!("{}; {shown}", presenter.device_name()?))
    }

    /// The frame last presented: width, height and its texels as B, G, R, A bytes.
    pub fn last_frame(&self) -> Option<(u32, u32, Vec<u8>)> {
        let mut presenter = self.lock().ok()?;
        let (shape, bytes) = presenter.last_surface().ok()??;
        drop(presenter);
        Some((shape.width, shape.height, shape.to_bgra(&bytes)))
    }

    pub(super) fn renderer(&self) -> Result<std::sync::MutexGuard<'_, DeviceRenderer>, Error> {
        self.renderer
            .lock()
            .map_err(|_| Error::Driver("the renderer lock is poisoned".into()))
    }

    pub(super) fn lock(&self) -> Result<std::sync::MutexGuard<'_, Presenter>, Error> {
        self.presenter
            .lock()
            .map_err(|_| Error::Driver("the presenter lock is poisoned".into()))
    }
}

fn refuse(operation: &str, error: Error) -> RegistryError {
    RegistryError::new(HOST, operation, error.to_string())
}

fn shape(surface: &Surface) -> Result<SurfaceShape, Error> {
    let shape = SurfaceShape {
        format: DisplayFormat::from_word(surface.pixel_format)?,
        width: surface.width,
        height: surface.height,
        pitch: surface.pitch,
    };
    shape.byte_count().map(|_| shape)
}

/// Shows a display buffer as guest memory holds it, detiled when it is tiled.
fn from_memory(
    presenter: &mut Presenter,
    surface: &Surface,
    shape: SurfaceShape,
    memory: &dyn GuestAccess,
) -> Result<(), RegistryError> {
    let picture = match surface.tiled {
        true => Some(super::tiled_display::read(surface, &shape, memory)?),
        false => None,
    };
    let mut failure = None;
    let shown = presenter.present_surface(shape, |bytes| {
        let row = surface.width as usize * 4;
        match &picture {
            Some(rows) => {
                let padded = bytes.chunks_mut(surface.pitch as usize * 4);
                for (target, source) in padded.zip(rows.chunks(row)) {
                    target[..row].copy_from_slice(source);
                }
            }
            None => failure = memory.read(surface.address, bytes).err(),
        }
        Ok(())
    });
    match failure {
        Some(error) => Err(error),
        None => shown.map_err(|error| refuse("present", error)),
    }
}

impl GraphicsHost for Host {
    fn register_surface(&self, surface: &Surface) -> Result<(), RegistryError> {
        shape(surface)
            .map(|_| ())
            .map_err(|error| refuse("register surface", error))
    }

    fn present(
        &self,
        surface: Option<&Surface>,
        memory: &dyn GuestAccess,
    ) -> Result<(), RegistryError> {
        let flip = self.flips.fetch_add(1, Ordering::Relaxed);
        let failed = |error: Error| refuse("present", error);
        let mut renderer = timed(Phase::Waits, || self.renderer()).map_err(failed)?;
        let mut presenter = self.lock().map_err(failed)?;
        let Some(surface) = surface else {
            return presenter.present_blank().map_err(failed);
        };
        // What was rendered into the buffer is what the flip shows; memory holds it only
        // when nothing was.
        let shape = shape(surface).map_err(failed)?;
        let rendered = timed(Phase::Present, || {
            renderer.present(&mut presenter, surface.address, shape)
        });
        if !rendered.map_err(failed)? {
            timed(Phase::Present, || {
                from_memory(&mut presenter, surface, shape, memory)
            })?;
        }
        frame_dump::write_flip(self.frame_dump.as_deref(), flip, &mut presenter)
            .map_err(|error| refuse("frame dump", error))
    }

    fn present_rendered(&self, surface: &Surface) -> Result<bool, RegistryError> {
        let failed = |error: Error| refuse("present rendered", error);
        let shape = shape(surface).map_err(failed)?;
        self.show_rendered(surface, shape).map_err(failed)
    }

    fn submit(
        &self,
        buffers: &[(CommandBuffer, CommandBuffer)],
        memory: &dyn GuestAccess,
    ) -> Result<Vec<GraphicsEvent>, RegistryError> {
        self.run_buffers(buffers, memory)
            .map_err(|error| refuse("submit", error))
    }

    fn execute(&self, words: &[u32], memory: &dyn GuestAccess) -> Result<(), RegistryError> {
        self.run_words(words, memory)
            .map_err(|error| refuse("the driver's own packets", error))
    }

    fn frame_done(&self) -> Result<(), RegistryError> {
        Ok(())
    }
}
