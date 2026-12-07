//! The queue's way to the device, and the host's side of a flip of a rendered PS5 buffer.

use std::sync::atomic::Ordering;

use os::{GuestAccess, RegistryError, Surface};

use super::{Outside, State};
use crate::model::gfx10::DrawSource;
use crate::model::{Error, SurfaceShape};
use crate::services::executor::Renderer;
use crate::services::flushes::Flush;
use crate::services::frame_dump;
use crate::services::host::Host;
use crate::services::phases::{Phase, timed};
use crate::services::renderer::gfx10::Draw;

/// Who has the host. It may be made when it is first asked for.
pub trait HostSource: Send + Sync {
    fn host(&self) -> Result<&Host, RegistryError>;

    /// The thread the host's command buffers run on, if they are queued (docs/12 F1).
    fn commands(&self) -> Result<Option<&crate::CommandThread>, RegistryError> {
        Ok(None)
    }
}

impl HostSource for Host {
    fn host(&self) -> Result<&Host, RegistryError> {
        Ok(self)
    }
}

/// Runs a draw (`draw_run`), and says what its programs did (`dispatch/diagnostic.rs`).
pub(super) fn draw(
    outside: Outside<'_>,
    state: &State,
    source: DrawSource,
    count: u32,
) -> Result<(), Error> {
    let name = crate::services::renderer::gfx10::programs_named(state);
    let ran = draw_run(outside, state, source, count);
    let words = || crate::services::renderer::gfx10::user_words(state);
    super::dispatch::diagnostic::judged(("draw", &name), words, ran)
}

/// Runs a draw to its end. Every lock it takes is free again when it returns. It counts a
/// depth test on a surface with HTILE.
fn draw_run(
    outside: Outside<'_>,
    state: &State,
    source: DrawSource,
    count: u32,
) -> Result<(), Error> {
    crate::services::gfx10_textures::draw_starts();
    let Some(host) = outside.source else {
        return Err(Error::Driver(
            "a gfx10 draw with no device to draw on".to_owned(),
        ));
    };
    let host = host.host()?;
    let run = || -> Result<bool, Error> {
        let mut renderer = timed(Phase::Waits, || host.renderer())?;
        // Holding it also holds the device's queue, until the draw has finished.
        let presenter = host.lock()?;
        let supported = presenter.context().supported;
        let draw = Draw {
            state,
            source,
            count,
            point: outside.points.load(Ordering::Relaxed),
            unrestricted_depth: supported.unrestricted_depth_range && supported.depth_clamp_control,
            alpha_targets: supported.alpha_targets,
        };
        renderer.draw_gfx10(draw, outside.guest)
    };
    if run()? {
        outside.counts.tested_with_htile();
    }
    Ok(())
}

/// For a report, with the draw log on: the vertex z of a draw, which isn't run. `None` without a
/// device or with the log off.
pub(super) fn report_depths(
    outside: Outside<'_>,
    state: &State,
    source: DrawSource,
    count: u32,
) -> Option<String> {
    let draw = Draw {
        state,
        source,
        count,
        point: outside.points.load(Ordering::Relaxed),
        // It isn't made, so nothing asks.
        unrestricted_depth: false,
        alpha_targets: false,
    };
    let host = match outside.source?.host() {
        Ok(host) => host,
        Err(error) => return Some(format!("isn't known: {error}")),
    };
    match host.renderer() {
        Ok(renderer) => renderer.report_depths(draw, outside.guest),
        Err(error) => Some(format!("isn't known: {error}")),
    }
}

/// Finishes the draws recorded so far, before a command that the CPU could act on, as the
/// PS4's executor does (`docs/waves/BATCH.md`, "Flush rules"). Nothing to do without a device.
pub(super) fn finish(source: Option<&dyn HostSource>, why: Flush) -> Result<(), Error> {
    let Some(source) = source else {
        return Ok(());
    };
    let host = source.host()?;
    let mut renderer = timed(Phase::Waits, || host.renderer())?;
    renderer.finish(why)
}

/// A buffer's end: its draws are finished whether it ran to its end or stopped, and a stop
/// whose draws can't be finished either says both.
pub(super) fn finished(
    ran: Result<(), Error>,
    source: Option<&dyn HostSource>,
) -> Result<(), Error> {
    let done = finish(source, Flush::BufferEnd);
    match (ran, done) {
        (Ok(()), Ok(())) => Ok(()),
        (Ok(()), Err(error)) => Err(error),
        (Err(stop), Ok(())) => Err(stop),
        (Err(Error::LifecycleStop(_)), Err(error)) => Err(error),
        (Err(stop), Err(Error::LifecycleStop(_))) => Err(stop),
        (Err(stop), Err(error)) => Err(Error::Submitted(format!(
            "{stop}; finishing the draws before it: {error}"
        ))),
    }
}

/// Why the queue must not use this memory, once it holds what dispatches stored there
/// (`renderer/gfx10/stored_back.rs`). Nothing is drawn without a device.
pub(super) fn check_memory(
    (source, guest): (Option<&dyn HostSource>, &dyn GuestAccess),
    address: u64,
    bytes: u64,
) -> Result<(), String> {
    let Some(source) = source else {
        return Ok(());
    };
    let host = source.host().map_err(|error| error.to_string())?;
    let mut renderer = host.renderer().map_err(|error| error.to_string())?;
    renderer.use_memory(address, bytes, guest)
}

impl Host {
    /// Shows what PS5 draws rendered at the surface; false when they rendered nothing there.
    ///
    /// **The target's stored values are shown as they are.** The title's display buffer is
    /// registered as sRGB and drawn into as unorm, and neither reference converts between
    /// them: rps5e copies the image to a `B8G8R8A8_UNORM` one (`ps5gpu/src/backend.rs:3156-3206`)
    /// and AnyPS5 blits its `B8G8R8A8_UNORM` image (`DisplayFormat.cpp:38-48`). When AnyPS5
    /// can't blit, its draw reads the bits as `R32_UINT` (`PresentationPass.cpp:275`). So the
    /// rule is reference-matched. No console was measured, and it stays open.
    pub(in crate::services) fn show_rendered(
        &self,
        surface: &Surface,
        shape: SurfaceShape,
    ) -> Result<bool, Error> {
        let mut renderer = timed(Phase::Waits, || self.renderer())?;
        let mut presenter = self.lock()?;
        let shown = timed(Phase::Present, || {
            renderer.present_gfx10(&mut presenter, surface.address, shape)
        })?;
        if shown {
            let flip = self.flips.fetch_add(1, Ordering::Relaxed);
            frame_dump::write_flip(self.frame_dump.as_deref(), flip, &mut presenter)?;
        }
        drop(presenter);
        drop(renderer);
        if shown {
            self.pacing.wait();
        }
        Ok(shown)
    }
}
