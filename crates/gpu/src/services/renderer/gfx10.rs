//! A PS5 draw on the device: the gfx10 registers become the same request a PS4 draw does.
//! **State that isn't built is refused with its register and value** (`reader`). Nothing here
//! looks at a PS4 register, and no PS4 draw comes here.
//!
//! A target's memory never holds what was drawn (`model::gfx10::surfaces`). Everything a draw
//! reads goes through a check for that, so memory inside a target is never read.

mod bias;
mod build;
pub(crate) mod code;
mod color;
mod colors;
mod conservative;
pub(crate) mod dcc_fill;
mod dcc_single;
mod dcc_start;
mod depth;
mod depth_log;
mod depth_plane;
mod depth_start;
mod depth_surface;
pub(crate) mod dispatch_images;
pub(crate) mod dispatch_targets;
mod fetch;
mod fixed;
pub(super) mod htile;
pub(crate) mod htile_fill;
mod mapped_read;
mod mesh;
pub(super) mod modules;
mod pending;
mod points;
mod programs;
mod range;
mod reader;
mod resources;
mod stage;
mod stencil_back;
mod stencil_fill;
pub(crate) mod stored_back;
mod table_use;
mod target_back;
mod undrawn_levels;
mod variants;

use os::GuestAccess;
use stored_back::Wanted;

use super::{DeviceRenderer, draw_log, refuse};
use crate::model::gfx10::DrawSource;
use crate::model::{DisplayFormat, Error, SurfaceShape};
use crate::services::gfx10::{Checked, State};
use crate::services::gfx10_times::{self, Part};
use crate::services::platform::Presenter;
use crate::services::renderer::bound::Lookup;
use crate::services::renderer::request::TextureKey;

/// One draw packet, with the state it finds.
#[derive(Clone, Copy)]
pub(crate) struct Draw<'a> {
    pub state: &'a State,
    pub source: DrawSource,
    pub count: u32,
    /// The last point before it where the CPU could act (`Gfx10Queue::points`).
    pub point: u64,
    /// Whether the device takes a viewport whose depths go outside 0 to 1, and clamps depth to
    /// a range of its own.
    pub unrestricted_depth: bool,
    /// Whether the device has the alpha-only format (`Supported::alpha_targets`).
    pub alpha_targets: bool,
}

/// A draw's programs as a log names them: the address and hash of each.
pub(crate) fn programs_named(state: &State) -> String {
    let reader = reader::Reader(state);
    let (vertex, pixel) = (
        programs::VERTEX.named(reader),
        programs::PIXEL.named(reader),
    );
    format!("programs: vertex {vertex}, pixel {pixel}")
}

/// The 16 user words of each stage of a draw, for the diagnostic's refusal lines.
pub(crate) fn user_words(state: &State) -> String {
    let words = |place: &programs::Place| {
        let words = (0..16).map(|index| format!("{:08x}", state.shader(place.user_data + index)));
        words.collect::<Vec<_>>().join(", ")
    };
    let (vertex, pixel) = (words(&programs::VERTEX), words(&programs::PIXEL));
    format!("user words vertex [{vertex}], pixel [{pixel}]")
}

impl DeviceRenderer {
    /// Draws, or records the draw into the open batch (`htile::Cleared::draw`). Answers whether
    /// it tested depth on a surface with HTILE.
    pub fn draw_gfx10(&mut self, draw: Draw<'_>, guest: &dyn GuestAccess) -> Result<bool, Error> {
        // A draw that reads memory a dispatch stored an image to is made again once that
        // memory holds the image (`stored_back.rs`).
        let made = loop {
            let wanted = Wanted::default();
            match (self.build_gfx10(draw, guest, &wanted), wanted.take()) {
                (Err(_), Some(image)) => self.read_back(&image, guest)?,
                (made, _) => break made?,
            }
        };
        draw_log::log(made.as_ref().map(|made| &made.request));
        draw_log::note(|| programs_named(draw.state));
        let Some(made) = made else {
            return Ok(false);
        };
        depth_log::log(&made);
        // Queued below either way: the device's tables now hold what this draw brings.
        self.tables.commit(&made.request);
        for target in &made.targets {
            self.rendered.add(*target);
        }
        let written = made
            .request
            .depth
            .as_ref()
            .filter(|_| made.request.depth_test.write);
        if let Some(depth) = written.map(|depth| depth.target.address) {
            htile_fill::wrote(&mut self.rendered, depth);
        }
        let used = made.htile.map(|htile| (htile, draw.point));
        let depth = made.request.depth.as_ref();
        let waits = depth.is_some_and(|it| self.cleared.waits_on(it.target.address));
        if used.is_none() && !waits {
            // Neither HTILE rule applies: the recorder records it in order (F4).
            let queued = || self.recorder.record_gfx10(made.request);
            gfx10_times::timed(Part::Device, queued)?;
            return Ok(false);
        }
        // Only this reads a target's memory, and only its HTILE, so it needs the memory
        // without the check. It never writes it. Its counted clears and checks need the
        // device as it stands.
        self.recorder.note_targets(&made.request);
        let mut device = self.recorder.device()?;
        let on_device = || self.cleared.draw(&mut device, &made.request, used, guest);
        gfx10_times::timed(Part::Device, on_device)
    }

    fn build_gfx10(
        &self,
        draw: Draw<'_>,
        guest: &dyn GuestAccess,
        wanted: &Wanted,
    ) -> Result<Option<build::Made>, Error> {
        let rendered = &self.rendered;
        let check = |address, bytes| wanted.check(rendered, address, bytes);
        let memory = Checked::new(guest, &check);
        let preserves = self.preserves_special_floats;
        let recorder = &self.recorder;
        let textures = |key: &TextureKey| recorder.kept_texture(key);
        let tables = (&self.tables, recorder.table_images());
        let kept = (rendered, &self.gfx10_modules, &textures as Lookup, tables);
        let build = || build::request(draw, kept, preserves, &memory);
        gfx10_times::timed(Part::Building, build)
    }

    /// For a report, with the draw log on: the vertex z of a draw that isn't made, or why it
    /// isn't known. It only reads memory, through the same check as a draw.
    pub fn report_depths(&self, draw: Draw<'_>, guest: &dyn GuestAccess) -> Option<String> {
        let rendered = &self.rendered;
        let check = |address, bytes| rendered.check_memory(address, bytes);
        let memory = Checked::new(guest, &check);
        depth_log::wanted().then(|| {
            let found = depth_log::unmade(draw, rendered, &memory);
            found.unwrap_or_else(|error| format!("isn't known: {error}"))
        })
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
        let blue_first = shape.format == DisplayFormat::Bgra8Srgb;
        if !target.shows(width, height, blue_first) {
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
