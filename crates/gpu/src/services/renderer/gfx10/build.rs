//! Putting a draw's request together.

use ash::vk;
use os::GuestAccess;
use shader::FetchedBuffer;

use super::fetch::Indices;
use super::htile::Use;
use super::modules::Modules;
use super::reader::Reader;
use super::resources::{Guest, Tables};
use super::{Draw, colors, dcc_start, depth, fixed, mesh, points, refuse, resources, stage};
use crate::constants::gfx10_draw::*;
use crate::model::Error;
use crate::model::gfx10::surfaces::{Rendered, Target};
use crate::services::gfx10_times::{self, Part};
use crate::services::renderer::bound::Lookup;
use crate::services::renderer::request::{Bound, DrawRequest, StageRequest, StreamBytes};

/// A draw in the device's terms, and the targets it draws into.
pub(super) struct Made {
    pub request: DrawRequest,
    pub targets: Vec<Target>,
    /// How it uses a depth surface with HTILE.
    pub htile: Option<Use>,
    /// Its vertex program's formatted loads, with their bindings (`depth_log`).
    pub fetched: Vec<(u32, FetchedBuffer)>,
}

/// Refuses a texture in memory that shares any with the draw's own targets, which aren't among
/// those drawn into yet.
fn apart(stage: &StageRequest, targets: &[Target]) -> Result<(), Error> {
    let mut own = Rendered::default();
    targets.iter().for_each(|target| own.add(*target));
    for (_, bound) in &stage.bound {
        if let Bound::Texture(texture) = bound {
            let bytes = texture.bytes.len() as u64;
            own.check_memory(texture.key.address, bytes)
                .map_err(Error::Unsupported)?;
        }
    }
    Ok(())
}

/// The draw's request; `None` when its scissor leaves nothing to draw. `preserves` says
/// whether the device can keep special floats. Its programs' modules are kept in `modules`,
/// `textures` finds the device's kept textures, and `tables` the kept tables (`Guest`).
pub(super) fn request(
    draw: Draw<'_>,
    (rendered, modules, textures, tables): (&Rendered, &Modules, Lookup<'_>, Tables<'_>),
    preserves: bool,
    memory: &dyn GuestAccess,
) -> Result<Option<Made>, Error> {
    let reader = Reader(draw.state);
    reader.check_known()?;
    let fast = mesh::fast_launch(reader, draw.source)?;
    let (outputs, depth) = (colors::outputs(reader)?, depth::depth(reader)?);
    let (topology, rectangle_list) = fixed::primitives(reader, draw.count)?;
    points::check(reader, topology, draw.alpha_targets)?;
    let mut raster = fixed::raster(reader, rectangle_list)?;
    let clear = depth.as_ref().and_then(|depth| depth.clear);
    let unrestricted = draw.unrestricted_depth;
    let viewport = fixed::viewport(reader, &mut raster, depth.as_ref(), unrestricted)?;
    super::bias::apply(reader, &mut raster, depth.as_ref())?;
    // An alpha-only target is blended by the alpha equation, against what it holds as the
    // destination's alpha: the console blends each of the program's channels before the
    // swap stores it, alpha by the alpha equation (reference-matched: AnyPS5
    // `tests/execution/ReversedOrderBlend.cpp:356-379`, `SWAP_ALT_REV` stores channel 3 first).
    let alpha_only = outputs
        .iter()
        .any(|it| it.spec.format == vk::Format::A8_UNORM_KHR);
    if alpha_only && !draw.alpha_targets {
        return refuse(
            "a one-channel colour target in the reversed alternate order, on a device without \
             VK_KHR_maintenance5's alpha-only format",
        );
    }
    let mut targets = Vec::new();
    let colour = |it: &colors::Output| (it.target, it.blend.enabled, Some(it.slot));
    targets.extend(outputs.iter().map(colour));
    targets.extend(
        depth
            .as_ref()
            .map(|depth| (depth.target, clear.is_none(), None)),
    );
    let starts = dcc_start::check(&targets, rendered, reader, memory)?;
    let targets: Vec<Target> = targets.into_iter().map(|(target, ..)| target).collect();
    let sizes = targets.iter().map(|it| it.layout.drawn());
    let Some(extent) = sizes.reduce(|a, b| (a.0.min(b.0), a.1.min(b.1))) else {
        return refuse("a draw that writes neither colour nor depth");
    };
    let scissor = fixed::scissor(reader, extent)?;
    if scissor.right <= scissor.left || scissor.bottom <= scissor.top {
        return Ok(None);
    }
    let writes_color = !outputs.is_empty();
    let shape = (colors::layers(reader, &outputs)?, rectangle_list);
    let guest = Guest {
        rendered,
        memory,
        modules,
        textures,
        tables: tables.0,
        table_images: tables.1,
    };
    let index_buffer = resources::indices(draw, memory)?;
    // What the hardware adds to an index before the program starts. The bases that the
    // program itself adds are in its user words.
    let offset = draw.state.user_config(INDEX_OFFSET).cast_signed();
    let source = (index_buffer.as_ref(), draw.count);
    let indices = Indices::new(source, offset, draw.state.instances)?;
    let vertex = gfx10_times::timed(Part::VertexStages, || {
        stage::vertex(reader, shape, &indices, preserves, guest)
    })?;
    let mesh = mesh::shape(fast, vertex.mesh)?;
    let (vertex, geometry, fetched) = (vertex.stage, vertex.geometry, vertex.fetched);
    // A stencil test counts as a write: what it writes isn't asked here.
    let writes_depth = depth
        .as_ref()
        .is_some_and(|it| it.test.write || it.stencil.is_some());
    let pixel = gfx10_times::timed(Part::PixelStages, || {
        stage::pixel(
            reader,
            (writes_color, writes_depth, shape),
            preserves,
            guest,
        )
    })?;
    let pixel = match pixel {
        Some((stage, exports)) => colors::exported(&outputs, &exports).map(|()| Some(stage))?,
        None => None,
    };
    for stage in [Some(&vertex), pixel.as_ref()].into_iter().flatten() {
        apart(stage, &targets)?;
    }
    let mut constants = [0.0; 4];
    for (index, constant) in constants.iter_mut().enumerate() {
        *constant = reader.float(BLEND_CONSTANTS + index)?;
    }
    let htile = depth.as_ref().and_then(|depth| depth.htile);
    let request = DrawRequest {
        colors: colors::specs(&outputs, &starts.color)?,
        feedback: Vec::new(),
        depth_start: starts.depth,
        depth: depth.as_ref().map(|depth| depth.spec),
        extent: vk::Extent2D {
            width: extent.0,
            height: extent.1,
        },
        stencil: depth.as_ref().and_then(|depth| depth.stencil),
        vertex,
        mesh,
        geometry,
        pixel,
        streams: Vec::new(),
        indices: index_buffer.map(|(bytes, kind)| (StreamBytes::Read(bytes), kind)),
        topology,
        count: draw.count,
        instances: draw.state.instances,
        vertex_offset: offset,
        viewport,
        scissor,
        raster,
        blend_constants: constants,
        depth_test: depth.map_or(depth::OFF, |depth| depth.test),
    };
    Ok(Some(Made {
        request,
        targets,
        htile,
        fetched,
    }))
}

#[cfg(test)]
#[path = "tests/depth_start.rs"]
mod depth_start;
#[cfg(test)]
#[path = "tests/discards.rs"]
mod discards;
#[cfg(test)]
#[path = "tests/range.rs"]
mod range;
#[cfg(test)]
#[path = "tests/refusals.rs"]
mod refusals;
#[cfg(test)]
#[path = "tests/scene.rs"]
pub(super) mod scene;
#[cfg(test)]
#[path = "tests/target_formats.rs"]
mod target_formats;
#[cfg(test)]
#[path = "tests/build.rs"]
mod tests;
#[cfg(test)]
#[path = "tests/without_colour.rs"]
mod without_colour;
