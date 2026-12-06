//! Putting a draw's request together.

use ash::vk;
use os::GuestAccess;
use shader::FetchedBuffer;

use super::fetch::Indices;
use super::htile::Use;
use super::modules::Modules;
use super::reader::Reader;
use super::resources::Guest;
use super::{Draw, color, dcc_start, depth, fixed, mesh, points, refuse, resources, stage};
use crate::constants::gfx10_draw::*;
use crate::model::Error;
use crate::model::gfx10::surfaces::{Rendered, Target};
use crate::services::gfx10_times::{self, Part};
use crate::services::renderer::bound::Lookup;
use crate::services::renderer::formats;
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

/// How many layers the view of the draw's target has. More than one needs the device's
/// `shaderOutputLayer`, which isn't turned on.
fn layers(reader: Reader<'_>, writes_color: bool) -> Result<u32, Error> {
    let register = if writes_color { COLOR_VIEW } else { DEPTH_VIEW };
    match color::layers(reader.get(register)?) {
        1 => Ok(1),
        layers => refuse(format!(
            "a view of {layers} layers (context register {register:#x})"
        )),
    }
}

/// The draw's request; `None` when its scissor leaves nothing to draw. `preserves` says
/// whether the device can keep special floats. Its programs' modules are kept in `modules`,
/// and `textures` finds the device's kept textures.
pub(super) fn request(
    draw: Draw<'_>,
    (rendered, modules, textures): (&Rendered, &Modules, Lookup<'_>),
    preserves: bool,
    memory: &dyn GuestAccess,
) -> Result<Option<Made>, Error> {
    let reader = Reader(draw.state);
    reader.check_known()?;
    let fast = mesh::fast_launch(reader, draw.source)?;
    let written = color::written(reader)?;
    let (color, depth) = (color::target(reader)?, depth::depth(reader)?);
    let (topology, rectangle_list) = fixed::primitives(reader, draw.count)?;
    points::check(reader, topology, draw.alpha_targets)?;
    let mut raster = fixed::raster(reader, rectangle_list)?;
    let clear = depth.as_ref().and_then(|depth| depth.clear);
    let unrestricted = draw.unrestricted_depth;
    let viewport = fixed::viewport(reader, &mut raster, depth.as_ref(), unrestricted)?;
    let blend = fixed::blend(reader, written)?;
    // An alpha-only target is blended by the alpha equation, against what it holds as the
    // destination's alpha: the console blends each of the program's channels before the
    // swap stores it, alpha by the alpha equation (reference-matched: AnyPS5
    // `tests/execution/ReversedOrderBlend.cpp:356-379`, `SWAP_ALT_REV` stores channel 3 first).
    let alpha_only = color.is_some_and(|(spec, _)| spec.format == vk::Format::A8_UNORM_KHR);
    if alpha_only && !draw.alpha_targets {
        return refuse(
            "a one-channel colour target in the reversed alternate order, on a device without \
             VK_KHR_maintenance5's alpha-only format",
        );
    }
    let mut targets = Vec::new();
    targets.extend(color.map(|(_, target)| (target, blend.enabled)));
    targets.extend(depth.as_ref().map(|depth| (depth.target, clear.is_none())));
    let starts = dcc_start::check(&targets, rendered, reader, memory)?;
    let targets: Vec<Target> = targets.into_iter().map(|(target, _)| target).collect();
    let sizes = targets.iter().map(|it| (it.layout.width, it.layout.height));
    let Some(extent) = sizes.reduce(|a, b| (a.0.min(b.0), a.1.min(b.1))) else {
        return refuse("a draw that writes neither colour nor depth");
    };
    let scissor = fixed::scissor(reader, extent)?;
    if scissor.right <= scissor.left || scissor.bottom <= scissor.top {
        return Ok(None);
    }
    let writes_color = color.is_some();
    let shape = (layers(reader, writes_color)?, rectangle_list);
    let guest = Guest {
        rendered,
        memory,
        modules,
        textures,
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
    let pixel = gfx10_times::timed(Part::PixelStages, || {
        stage::pixel(reader, (writes_color, shape), preserves, guest)
    })?;
    for stage in [Some(&vertex), pixel.as_ref()].into_iter().flatten() {
        apart(stage, &targets)?;
    }
    let (source, function, target) = blend.color;
    let (alpha_source, alpha_function, alpha_target) = blend.alpha;
    let mut constants = [0.0; 4];
    for (index, constant) in constants.iter_mut().enumerate() {
        *constant = reader.float(BLEND_CONSTANTS + index)?;
    }
    let htile = depth.as_ref().and_then(|depth| depth.htile);
    let request = DrawRequest {
        color: color.map(|(spec, _)| spec),
        color_start: starts.color,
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
        blend,
        blend_factors: [
            formats::blend_factor(source)?,
            formats::blend_factor(target)?,
            formats::blend_factor(alpha_source)?,
            formats::blend_factor(alpha_target)?,
        ],
        blend_functions: [
            formats::blend_function(function)?,
            formats::blend_function(alpha_function)?,
        ],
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
