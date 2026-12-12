//! The GPU stack as the system libraries see it: `os::GraphicsHost` over the presenter and the
//! command executor. One lock orders everything the device does.

mod from_memory;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use os::{CommandBuffer, GraphicsEvent, GraphicsHost, GuestAccess, RegistryError, Surface};

use super::close_gate::CloseGate;
use super::executor::Executor;
use super::frame_dump;
use super::phases::{Phase, timed};
use super::platform::Presenter;
use super::renderer::DeviceRenderer;
use crate::model::Error;
use from_memory::shape;

/// How a run shows its frames.
#[derive(Clone, Debug, Default)]
pub struct HostOptions {
    /// The player's window handle; `None` runs without one, and without the GPU keep-alive.
    pub window: Option<isize>,
    /// A folder that receives the first flips as PNG files.
    pub frame_dump: Option<PathBuf>,
    /// The title's pipeline cache file (docs/12 F9); its folder holds the module store too.
    pub pipeline_cache: Option<PathBuf>,
    /// A PS4 title's run: no PS5 bindless tables to keep (`platform::driver_settings::values`).
    pub ps4: bool,
}

/// Locks are taken in the order executor, renderer, presenter; whoever uses the device's
/// queue holds the presenter's.
pub struct Host {
    pub(super) pacing: Arc<super::pacing::Pacer>,
    presenter: CloseGate<Presenter>,
    executor: Mutex<Executor>,
    renderer: Mutex<DeviceRenderer>,
    pub(super) frame_dump: Option<PathBuf>,
    pub(super) flips: AtomicU64,
    pub(super) shown: super::shown::Shown,
    pub(super) submits: AtomicU64,
}

impl Host {
    pub fn create(options: HostOptions) -> Result<Self, Error> {
        Self::create_with_pacer(options, Arc::new(super::pacing::Pacer::default()))
    }

    pub fn create_with_pacer(
        options: HostOptions,
        pacing: Arc<super::pacing::Pacer>,
    ) -> Result<Self, Error> {
        let presenter = Presenter::create(options.window, !options.ps4)?;
        if let Some(path) = &options.pipeline_cache {
            eprintln!("{}", presenter.context().keep_pipeline_cache(path));
        }
        let renderer = DeviceRenderer::create(presenter.context(), &options.pipeline_cache)?;
        (options.window.is_some()).then(|| super::platform::start_gpu_keepalive(&pacing));
        Ok(Self {
            pacing,
            shown: presenter.shown.clone(),
            presenter: CloseGate::new(presenter),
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
        let patience = crate::constants::present::CAPTURE_PATIENCE;
        let mut presenter = self.presenter.retained_within(patience)?;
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
        self.presenter.enter()
    }

    /// Off the UI thread: stop new access, drain the current presentation, detach its surface.
    /// The title's pipeline cache is saved then: a run's process ends after this without
    /// dropping the device, so a save at drop alone never happens (docs/12 F9).
    pub fn close_window(&self) -> Result<(), Error> {
        if let Ok(renderer) = self.renderer.try_lock() {
            for line in renderer.kept_lines() {
                eprintln!("{line}");
            }
        }
        let closed = self.presenter.close(Presenter::detach);
        if let Ok(presenter) = self.presenter.retained() {
            match presenter.context().save_pipeline_cache() {
                Ok(Some(line)) => eprintln!("{line}"),
                Ok(None) => {}
                Err(error) => eprintln!("pipeline cache not saved: {error}"),
            }
        }
        closed
    }
}

fn refuse(operation: &str, error: Error) -> RegistryError {
    error.into_registry(operation)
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
        let failed = |error: Error| refuse("present", error);
        let mut renderer = timed(Phase::Waits, || self.renderer()).map_err(failed)?;
        let mut presenter = timed(Phase::Waits, || self.lock()).map_err(failed)?;
        let flip = self.flips.fetch_add(1, Ordering::Relaxed);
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
                from_memory::present(&mut presenter, surface, shape, memory)
            })?;
        }
        frame_dump::write_flip(self.frame_dump.as_deref(), flip, &mut presenter)
            .map_err(|error| refuse("frame dump", error))?;
        drop(presenter);
        drop(renderer);
        timed(Phase::Limit, || self.pacing.wait());
        Ok(())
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
        // At the call, as the trait says: what the buffers put off lands before it returns.
        let ran = self.run_buffers(buffers, memory);
        let landed = ran.and_then(|mut events| {
            events.extend(self.land(memory)?);
            Ok(events)
        });
        landed.map_err(|error| refuse("submit", error))
    }

    fn execute(&self, words: &[u32], memory: &dyn GuestAccess) -> Result<(), RegistryError> {
        self.run_words(words, memory)
            .map_err(|error| refuse("the driver's own packets", error))
    }

    fn frame_done(&self) -> Result<(), RegistryError> {
        Ok(())
    }
}
