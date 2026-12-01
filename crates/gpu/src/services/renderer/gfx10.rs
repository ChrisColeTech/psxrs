//! A PS5 draw on the device: the gfx10 registers become the same request a PS4 draw does.
//! **State that isn't built is refused with its register and value** (`reader`). Nothing here
//! looks at a PS4 register, and no PS4 draw comes here.
//!
//! A target's memory never holds what was drawn (`model::gfx10::surfaces`). Everything a draw
//! reads goes through a check for that, so memory inside a target is never read.

mod build;
mod code;
mod color;
mod depth;
mod fetch;
mod fixed;
pub(super) mod htile;
mod programs;
mod range;
mod reader;
mod resources;
mod stage;

use os::GuestAccess;

use super::{DeviceRenderer, draw_log, refuse};
use crate::constants::DRAW_LOG_ENV;
use crate::model::gfx10::DrawSource;
use crate::model::{Error, SurfaceShape};
use crate::services::gfx10::{Checked, State};
use crate::services::platform::Presenter;

/// One draw packet, with the state it finds.
#[derive(Clone, Copy)]
pub(crate) struct Draw<'a> {
    pub state: &'a State,
    pub source: DrawSource,
    pub count: u32,
    /// The last point before it where the CPU could act (`Gfx10Queue::points`).
    pub point: u64,
    /// Whether the device takes a viewport whose depths go outside 0 to 1.
    pub unrestricted_depth: bool,
}

impl DeviceRenderer {
    /// Draws, and waits until the device has finished. Answers whether it tested depth on a
    /// surface with HTILE.
    pub fn draw_gfx10(&mut self, draw: Draw<'_>, guest: &dyn GuestAccess) -> Result<bool, Error> {
        let rendered = &self.rendered;
        let check = |address, bytes| rendered.check_memory(address, bytes);
        let memory = Checked::new(guest, &check);
        let preserves = self.preserves_special_floats;
        let made = build::request(draw, rendered, preserves, &memory)?;
        if std::env::var_os(DRAW_LOG_ENV).is_some() {
            let line = made.as_ref().map(|made| draw_log::line(&made.request));
            let line = line.unwrap_or_else(|| "nothing: its scissor is empty".to_owned());
            eprintln!("draw log: {line}");
        }
        let Some(made) = made else {
            return Ok(false);
        };
        // Only this reads a target's memory, and only its HTILE, so it needs the memory
        // without the check. It never writes it.
        let (device, request) = (&mut self.device, &made.request);
        let used = made.htile.map(|htile| (htile, draw.point));
        let tested = self.cleared.draw(device, request, used, guest)?;
        for target in made.targets {
            self.rendered.add(target);
        }
        Ok(tested)
    }

    /// Why guest memory must not be used: it belongs to a PS5 target that was drawn into.
    pub fn check_memory(&self, address: u64, bytes: u64) -> Result<(), String> {
        self.rendered.check_memory(address, bytes)
    }

    /// Shows what was rendered into a PS5 display buffer. Answers false when nothing was. A
    /// buffer that shares memory with a target and isn't that target, or has another shape,
    /// is refused: neither the image nor the memory is known to be what it shows.
    pub fn present_gfx10(
        &mut self,
        presenter: &mut Presenter,
        address: u64,
        shape: SurfaceShape,
    ) -> Result<bool, Error> {
        let (width, height) = (shape.width, shape.height);
        let Some(target) = self.rendered.at(address) else {
            let unused = self.rendered.check_display(address, width, height);
            return unused.map(|()| false).map_err(Error::Unsupported);
        };
        if !target.shows(width, height) {
            return refuse(format!(
                "a flip of the {width} x {height} display buffer at {address:#x}, which was \
                 drawn into as {:?}",
                target.layout
            ));
        }
        match self.present(presenter, address, shape)? {
            true => Ok(true),
            false => refuse(format!("the target at {address:#x} has no image to show")),
        }
    }
}
