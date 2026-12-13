//! The commands of one draw (`record.rs`): what it needs outside rendering, then inside it its
//! clears, pipeline, dynamic state, sets, streams and the draw call.

use std::collections::HashMap;

use ash::vk;

use super::Target;
use super::objects::DrawObjects;
use crate::model::Error;
use crate::services::platform::in_flight;
use crate::services::renderer::request::DrawRequest;

/// Records what the draw needs outside rendering: its sampled targets' layouts, part copies
/// and stored-to targets.
pub(super) fn prepare(
    device: &ash::Device,
    buffer: vk::CommandBuffer,
    request: &DrawRequest,
    objects: &DrawObjects,
    targets: &mut HashMap<u64, Target>,
    #[cfg(target_os = "macos")] mut map: Option<&mut super::recorder_map::Map>,
) -> Result<(), Error> {
    #[cfg(target_os = "macos")]
    if let Some(map) = map.as_deref_mut() {
        map.prepare(request, targets);
    }
    // Kept tables' targets too, but those the draw draws into, which are attached in the same
    // layout; a barrier only where the layout changes.
    let drawn: Vec<u64> = request.drawn_into().map(|spec| spec.address).collect();
    let tables = (objects.table_targets.iter()).filter(|it| !drawn.contains(it));
    // A depth target the draw samples and doesn't write: attached and sampled read-only when
    // the device has an attachment feedback loop. Without one the shader samples a **copy**
    // (`parts.rs`), so the target is attached in the ordinary layout and never put in a
    // sampled one: reading an attachment is what Metal does not support.
    let read_depth = super::record::read_depth(request, objects);
    // The copy `sets::target` made for a depth target the draw samples itself.
    let copied_depth = super::depth_read::copied_depth(request, objects, targets);
    for address in objects.sampled_targets.iter().chain(tables) {
        if Some(*address) == copied_depth {
            continue;
        }
        let missing = || super::record::missing(*address);
        let target = targets.get_mut(address).ok_or_else(missing)?;
        let sampled = target.sampled_by(read_depth == Some(*address));
        target.image.transition(buffer, sampled);
    }
    super::parts::record(
        device,
        buffer,
        &objects.parts,
        targets,
        #[cfg(target_os = "macos")]
        map,
    )?;
    // Its stored-to targets, before anything renders; its Global Data Share was zeroed once for
    // the batch by the host.
    super::storage_images::prepare(buffer, objects, targets)
}

/// A draw that clears depth or stencil clears its scissor rectangle before it draws.
fn clears(request: &DrawRequest) -> Vec<vk::ClearAttachment> {
    let Some(depth) = &request.depth else {
        return Vec::new();
    };
    let planes = [
        (vk::ImageAspectFlags::DEPTH, depth.clear.is_some()),
        (vk::ImageAspectFlags::STENCIL, depth.stencil_clear.is_some()),
    ];
    let depth_stencil = vk::ClearDepthStencilValue {
        depth: depth.clear.unwrap_or(0.0),
        stencil: depth.stencil_clear.unwrap_or(0),
    };
    let cleared = planes.iter().filter(|(_, cleared)| *cleared);
    cleared
        .map(|(aspect, _)| {
            vk::ClearAttachment::default()
                .aspect_mask(*aspect)
                .clear_value(vk::ClearValue { depth_stencil })
        })
        .collect()
}

/// Records the draw; the buffer is inside rendering into its attachments.
pub(super) fn commands(
    device: &ash::Device,
    buffer: vk::CommandBuffer,
    request: &DrawRequest,
    objects: &DrawObjects,
    pass: &mut super::pass::Pass,
) -> Result<(), Error> {
    let clears = clears(request);
    let area = &request.scissor;
    let cleared = [vk::ClearRect::default().layer_count(1).rect(vk::Rect2D {
        offset: vk::Offset2D {
            x: area.left,
            y: area.top,
        },
        extent: vk::Extent2D {
            width: (area.right - area.left) as u32,
            height: (area.bottom - area.top) as u32,
        },
    })];
    let (graphics, pipeline) = (vk::PipelineBindPoint::GRAPHICS, &objects.pipeline);
    // Each stream is bound with its own size, so a read past it is out of range (0 on a robust
    // device), not the next stream's bytes.
    let streams = objects.vertex_buffers.iter();
    let (vertex_buffers, places): (Vec<_>, Vec<_>) = streams
        .map(|place| (place.buffer, (place.offset, place.size)))
        .unzip();
    let (offsets, sizes): (Vec<_>, Vec<_>) = places.into_iter().unzip();
    let mesh = super::mesh_draw::grid(request, &objects.context)?;
    let rect = cleared[0].rect;
    let needed = pass.binding(super::pass::bound::Bound {
        pipeline: pipeline.pipeline,
        scissor: (
            rect.offset.x,
            rect.offset.y,
            rect.extent.width,
            rect.extent.height,
        ),
        blend: request.blend_constants.map(f32::to_bits),
    });
    // SAFETY: the buffer is recording inside rendering; the pipeline, sets and views are owned
    // by `objects` and the targets, and the buffer by the draw memory, which all outlive the
    // submission; the arrays above live through the calls that read them.
    unsafe {
        if !clears.is_empty() {
            device.cmd_clear_attachments(buffer, &clears, &cleared);
        }
        // Only what differs from the last draw's in this pass (`pass_bound.rs`, R7).
        if needed.pipeline {
            device.cmd_bind_pipeline(buffer, graphics, pipeline.pipeline);
        }
        if needed.scissor {
            device.cmd_set_scissor(buffer, 0, &[rect]);
        }
        if needed.blend {
            device.cmd_set_blend_constants(buffer, &request.blend_constants);
        }
        device.cmd_bind_descriptor_sets(buffer, graphics, pipeline.layout, 0, &objects.sets, &[]);
        if !vertex_buffers.is_empty() {
            let sizes = Some(sizes.as_slice());
            device.cmd_bind_vertex_buffers2(buffer, 0, &vertex_buffers, &offsets, sizes, None);
        }
        let (count, instances) = (request.count, request.instances);
        // A draw that binds its pipeline, or a large one, with its counts: not every draw,
        // whose lock moved the recorder's timing enough to hide the loss (FLWIN-REF).
        let large = u64::from(count) * u64::from(instances) >= in_flight::LARGE_DRAW;
        if needed.pipeline || large {
            let shape = (0, [count, instances, u32::from(mesh.is_some())]);
            in_flight::bound(buffer, in_flight::Work::Draw, pipeline.pipeline, shape);
        }
        match (&objects.index_buffer, &request.indices) {
            _ if let Some((tasks, grid)) = mesh => super::mesh_draw::record(tasks, buffer, grid),
            (Some(indices), Some((_, width))) => {
                device.cmd_bind_index_buffer(buffer, indices.buffer, indices.offset, *width);
                device.cmd_draw_indexed(buffer, count, instances, 0, request.vertex_offset, 0);
            }
            _ => device.cmd_draw(buffer, count, instances, request.vertex_offset as u32, 0),
        }
    }
    Ok(())
}
