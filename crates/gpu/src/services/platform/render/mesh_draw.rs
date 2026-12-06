//! A fast-launch draw on the device: the mesh pipeline's workgroups, one for each primitive
//! (`platform/mesh.rs`, `renderer/gfx10/mesh.rs`). Its program reads its vertex itself, so the
//! draw binds no vertex streams or indices, and it has no rectangle stage.

use ash::vk;

use crate::model::Error;
use crate::services::platform::context::Context;
use crate::services::renderer::request::DrawRequest;

/// The mesh draw's command and workgroups, `None` for a draw that isn't one. Refuses one the
/// device can't draw, before any of it is recorded.
pub(super) fn grid<'a>(
    request: &DrawRequest,
    context: &'a Context,
) -> Result<Option<(&'a ash::ext::mesh_shader::Device, [u32; 3])>, Error> {
    let Some(shape) = &request.mesh else {
        return Ok(None);
    };
    let (Some(limits), Some(tasks)) = (context.supported.mesh, &context.mesh_tasks) else {
        let what = "a fast-launch (mesh) draw, without VK_EXT_mesh_shader";
        return Err(Error::Unsupported(what.to_owned()));
    };
    let inputs = !request.streams.is_empty() || request.indices.is_some();
    if inputs || request.geometry.is_some() {
        return Err(Error::Unsupported(
            "a fast-launch (mesh) draw with vertex streams, indices or rectangles".to_owned(),
        ));
    }
    limits.check(shape)?;
    Ok(Some((
        tasks,
        limits.grid(request.count, request.instances)?,
    )))
}

/// Records the draw's workgroups.
pub(super) fn record(
    tasks: &ash::ext::mesh_shader::Device,
    buffer: vk::CommandBuffer,
    [x, y, z]: [u32; 3],
) {
    // SAFETY: the buffer is recording inside the draw's rendering, with a mesh pipeline bound
    // and its sets; the counts are within the device's limits (`MeshLimits::grid`).
    unsafe { tasks.cmd_draw_mesh_tasks(buffer, x, y, z) };
}
