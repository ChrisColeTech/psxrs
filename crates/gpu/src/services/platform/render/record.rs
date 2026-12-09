//! Recording one draw: target layouts, the render pass over the targets and
//! the draw call itself.

use std::collections::HashMap;

use ash::vk;

use super::Target;
use super::objects::DrawObjects;
use crate::model::Error;
use crate::services::renderer::request::DrawRequest;

fn missing(address: u64) -> Error {
    Error::Driver(format!("no render target at {address:#x}"))
}

/// Puts the target at `address` in `layout` to be drawn into, after every earlier draw, and
/// returns its view: `level`, the drawn level's when it holds more than one, or its own. It is
/// no longer fresh (never drawn into) afterwards.
fn attach(
    targets: &mut HashMap<u64, Target>,
    buffer: vk::CommandBuffer,
    (address, level): (u64, Option<vk::ImageView>),
    usual: vk::ImageLayout,
) -> Result<(vk::ImageView, vk::ImageLayout), Error> {
    let target = targets.get_mut(&address).ok_or_else(|| missing(address))?;
    let layout = target.drawn_layout(usual);
    target.image.attach(buffer, layout);
    target.fresh = false;
    target.writes += 1;
    Ok((level.unwrap_or_else(|| target.image.view()), layout))
}

/// Refuses a draw that can't be recorded, **before any of it is**: the rest of its batch must
/// still be submitted.
pub(super) fn check(
    request: &DrawRequest,
    objects: &DrawObjects,
    targets: &HashMap<u64, Target>,
) -> Result<(), Error> {
    super::mesh_draw::grid(request, &objects.context)?;
    let drawn_into = || request.drawn_into().map(|spec| spec.address);
    let sampled = &objects.sampled_targets;
    super::depth_read::refuse_own(request, sampled)?;
    let parts = objects.parts.iter().map(|part| part.source);
    let mut used = sampled.iter().copied().chain(drawn_into()).chain(parts);
    match used.find(|address| !targets.contains_key(address)) {
        Some(address) => Err(missing(address)),
        None => Ok(()),
    }
}

/// Records a draw that `check` allowed.
pub(super) fn draw(
    device: &ash::Device,
    buffer: vk::CommandBuffer,
    request: &DrawRequest,
    objects: &DrawObjects,
    targets: &mut HashMap<u64, Target>,
) -> Result<(), Error> {
    use vk::ImageLayout as Layout;
    // Kept tables' targets too, but those the draw draws into, which are attached below in
    // the same layout; a barrier only where the layout changes.
    let drawn: Vec<u64> = request.drawn_into().map(|spec| spec.address).collect();
    let tables = (objects.table_targets.iter()).filter(|it| !drawn.contains(it));
    // A depth target the draw samples and doesn't write: attached and sampled read-only.
    let read_depth = objects.sampled_depth(request);
    for address in objects.sampled_targets.iter().chain(tables) {
        let target = targets.get_mut(address).ok_or_else(|| missing(*address))?;
        let sampled = target.sampled_by(read_depth == Some(*address));
        target.image.transition(buffer, sampled);
    }
    super::parts::record(device, buffer, &objects.parts, targets)?;
    // A draw's Global Data Share append counter starts at zero: the console's is reset before
    // a list is built, and a counter carried across draws runs off its buffer.
    if let Some(gds) = objects.gds {
        // SAFETY: the buffer is the device's GDS, `GDS_BYTES` long, outside any render pass.
        unsafe {
            device.cmd_fill_buffer(buffer, gds, 0, crate::constants::GDS_BYTES, 0);
        }
    }
    // A target the pixel program stores texels to is a storage image for this draw: in
    // `GENERAL`, written like any store, and not attached (its program writes no colour).
    for address in &objects.storage_targets {
        let target = targets.get_mut(address).ok_or_else(|| missing(*address))?;
        target.image.attach(buffer, vk::ImageLayout::GENERAL);
        target.fresh = false;
        target.writes += 1;
    }
    // A target has its zeros, all of them, from when it was made (`RenderDevice::ensure`).
    let attachment = |view: vk::ImageView, layout: Layout| {
        vk::RenderingAttachmentInfo::default()
            .image_view(view)
            .image_layout(layout)
            .load_op(vk::AttachmentLoadOp::LOAD)
            .store_op(vk::AttachmentStoreOp::STORE)
    };
    // Each colour target at its export index; a place no output has is no attachment (a null
    // view), as the pipeline has no format there.
    let places = request.colors.iter().map(|it| it.index as usize + 1).max();
    let mut colors = vec![vk::RenderingAttachmentInfo::default(); places.unwrap_or(0)];
    for (color, level) in request.colors.iter().zip(&objects.attachments) {
        let usual = Layout::COLOR_ATTACHMENT_OPTIMAL;
        let (view, layout) = attach(targets, buffer, (color.target.address, *level), usual)?;
        colors[color.index as usize] = attachment(view, layout);
    }
    let mut rendering = vk::RenderingInfo::default()
        .render_area(vk::Rect2D::default().extent(request.extent))
        .layer_count(1)
        .color_attachments(&colors);
    let (depth_info, stencil_info);
    // A draw that clears depth or stencil clears its scissor rectangle before it draws.
    let mut clears = Vec::new();
    if let Some(depth) = &request.depth {
        let usual = match read_depth.and_then(|address| targets.get(&address)) {
            Some(target) => target.depth_read_layout(),
            None => Layout::DEPTH_STENCIL_ATTACHMENT_OPTIMAL,
        };
        let level = objects
            .attachments
            .get(request.colors.len())
            .copied()
            .flatten();
        let at = (depth.target.address, level);
        let (view, layout) = attach(targets, buffer, at, usual)?;
        depth_info = attachment(view, layout);
        rendering = rendering.depth_attachment(&depth_info);
        if depth.target.has_stencil() {
            stencil_info = attachment(view, layout);
            rendering = rendering.stencil_attachment(&stencil_info);
        }
        let planes = [
            (vk::ImageAspectFlags::DEPTH, depth.clear.is_some()),
            (vk::ImageAspectFlags::STENCIL, depth.stencil_clear.is_some()),
        ];
        let value = vk::ClearDepthStencilValue {
            depth: depth.clear.unwrap_or(0.0),
            stencil: depth.stencil_clear.unwrap_or(0),
        };
        for (aspect, _) in planes.iter().filter(|(_, cleared)| *cleared) {
            clears.push(
                vk::ClearAttachment::default()
                    .aspect_mask(*aspect)
                    .clear_value(vk::ClearValue {
                        depth_stencil: value,
                    }),
            );
        }
    }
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
    if let Some(count) = &objects.rectangles {
        count.begin(buffer);
    }
    if let Some(samples) = &objects.samples {
        samples.begin(buffer);
    }
    let (graphics, pipeline) = (vk::PipelineBindPoint::GRAPHICS, &objects.pipeline);
    // Each stream is bound with its own size, so a read past it is out of range (0 on a robust
    // device), not the next stream's bytes.
    let streams = objects.vertex_buffers.iter();
    let (vertex_buffers, places): (Vec<_>, Vec<_>) = streams
        .map(|place| (place.buffer, (place.offset, place.size)))
        .unzip();
    let (offsets, sizes): (Vec<_>, Vec<_>) = places.into_iter().unzip();
    let mesh = super::mesh_draw::grid(request, &objects.context)?;
    // SAFETY: the buffer is recording; the pipeline, sets and views are owned by `objects` and
    // the targets, and the buffer by the draw memory, which all outlive the submission; the
    // arrays above live through the calls that read them; the targets are in the layouts the
    // attachments name.
    unsafe {
        device.cmd_begin_rendering(buffer, &rendering);
        if !clears.is_empty() {
            device.cmd_clear_attachments(buffer, &clears, &cleared);
        }
        device.cmd_bind_pipeline(buffer, graphics, pipeline.pipeline);
        device.cmd_set_scissor(buffer, 0, &[cleared[0].rect]);
        device.cmd_set_blend_constants(buffer, &request.blend_constants);
        device.cmd_bind_descriptor_sets(buffer, graphics, pipeline.layout, 0, &objects.sets, &[]);
        if !vertex_buffers.is_empty() {
            let sizes = Some(sizes.as_slice());
            device.cmd_bind_vertex_buffers2(buffer, 0, &vertex_buffers, &offsets, sizes, None);
        }
        let (count, instances) = (request.count, request.instances);
        match (&objects.index_buffer, &request.indices) {
            _ if let Some((tasks, grid)) = mesh => super::mesh_draw::record(tasks, buffer, grid),
            (Some(indices), Some((_, width))) => {
                device.cmd_bind_index_buffer(buffer, indices.buffer, indices.offset, *width);
                device.cmd_draw_indexed(buffer, count, instances, 0, request.vertex_offset, 0);
            }
            _ => device.cmd_draw(buffer, count, instances, request.vertex_offset as u32, 0),
        }
        device.cmd_end_rendering(buffer);
    }
    if let Some(samples) = &objects.samples {
        samples.end(buffer);
    }
    if let Some(count) = &objects.rectangles {
        count.end(buffer);
    }
    Ok(())
}
