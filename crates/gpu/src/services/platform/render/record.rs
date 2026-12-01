//! Recording one draw: texture uploads, target layouts, the render pass over the targets and
//! the draw call itself.

use std::collections::HashMap;

use ash::vk;

use super::Target;
use super::objects::DrawObjects;
use crate::model::Error;
use crate::services::platform::resources::layers;
use crate::services::renderer::request::DrawRequest;

fn missing(address: u64) -> Error {
    Error::Driver(format!("no render target at {address:#x}"))
}

/// Puts the target at `address` in `layout` and returns its view and whether it is fresh
/// (never drawn into); it is no longer fresh afterwards when `drawn`.
fn prepare(
    targets: &mut HashMap<u64, Target>,
    buffer: vk::CommandBuffer,
    address: u64,
    layout: vk::ImageLayout,
    drawn: bool,
) -> Result<(vk::ImageView, bool), Error> {
    let target = targets.get_mut(&address).ok_or_else(|| missing(address))?;
    target.image.transition(buffer, layout);
    let fresh = target.fresh;
    target.fresh &= !drawn;
    Ok((target.image.view(), fresh))
}

pub(super) fn draw(
    device: &ash::Device,
    buffer: vk::CommandBuffer,
    request: &DrawRequest,
    objects: &DrawObjects,
    targets: &mut HashMap<u64, Target>,
) -> Result<(), Error> {
    use vk::ImageLayout as Layout;
    let color = vk::ImageAspectFlags::COLOR;
    for upload in &objects.uploads {
        let image = &upload.image;
        let (writing, reading) = (
            Layout::TRANSFER_DST_OPTIMAL,
            Layout::SHADER_READ_ONLY_OPTIMAL,
        );
        let change = crate::services::platform::resources::transition;
        change(
            device,
            buffer,
            image.image,
            color,
            Layout::UNDEFINED,
            writing,
        );
        let region = [vk::BufferImageCopy::default()
            .buffer_row_length(upload.pitch)
            .image_subresource(layers(color))
            .image_extent(image.extent.into())];
        let staging = upload.staging.buffer;
        // SAFETY: the staging buffer holds pitch x height texels, the image is in the
        // transfer layout and the region is the whole image.
        unsafe { device.cmd_copy_buffer_to_image(buffer, staging, image.image, writing, &region) };
        change(device, buffer, image.image, color, writing, reading);
    }
    let drawn_into = [request.color, request.depth.map(|depth| depth.target)];
    for address in &objects.sampled_targets {
        if drawn_into
            .iter()
            .flatten()
            .any(|spec| spec.address == *address)
        {
            return Err(Error::Unsupported(format!(
                "a draw that samples its own target at {address:#x}"
            )));
        }
        prepare(
            targets,
            buffer,
            *address,
            Layout::SHADER_READ_ONLY_OPTIMAL,
            false,
        )?;
    }
    super::parts::record(device, buffer, &objects.parts, targets)?;
    let load = |clear: bool| match clear {
        true => vk::AttachmentLoadOp::CLEAR,
        false => vk::AttachmentLoadOp::LOAD,
    };
    let attachment = |view: vk::ImageView, layout: Layout, clear: bool| {
        vk::RenderingAttachmentInfo::default()
            .image_view(view)
            .image_layout(layout)
            .load_op(load(clear))
            .store_op(vk::AttachmentStoreOp::STORE)
    };
    // A target nothing drew into starts as zeros.
    let mut colors = Vec::new();
    if let Some(color) = &request.color {
        let layout = Layout::COLOR_ATTACHMENT_OPTIMAL;
        let (view, fresh) = prepare(targets, buffer, color.address, layout, true)?;
        colors.push(attachment(view, layout, fresh));
    }
    let mut rendering = vk::RenderingInfo::default()
        .render_area(vk::Rect2D::default().extent(request.extent))
        .layer_count(1)
        .color_attachments(&colors);
    let (depth_info, stencil_info);
    // A draw that clears depth or stencil clears its scissor rectangle before it draws.
    let mut clears = Vec::new();
    if let Some(depth) = &request.depth {
        let layout = Layout::DEPTH_STENCIL_ATTACHMENT_OPTIMAL;
        let (view, fresh) = prepare(targets, buffer, depth.target.address, layout, true)?;
        depth_info = attachment(view, layout, fresh);
        rendering = rendering.depth_attachment(&depth_info);
        if depth.target.has_stencil() {
            stencil_info = attachment(view, layout, fresh);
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
    let graphics = vk::PipelineBindPoint::GRAPHICS;
    let vertex_buffers: Vec<vk::Buffer> = objects
        .vertex_buffers
        .iter()
        .map(|held| held.buffer)
        .collect();
    let offsets = vec![0; vertex_buffers.len()];
    // SAFETY: the buffer is recording; the pipeline, sets, buffers and views are owned by
    // `objects` and the targets, which outlive the submission; the arrays above live through
    // the calls that read them; the targets are in the layouts the attachments name.
    unsafe {
        device.cmd_begin_rendering(buffer, &rendering);
        if !clears.is_empty() {
            device.cmd_clear_attachments(buffer, &clears, &cleared);
        }
        device.cmd_bind_pipeline(buffer, graphics, objects.pipeline);
        device.cmd_bind_descriptor_sets(buffer, graphics, objects.layout, 0, &objects.sets, &[]);
        if !vertex_buffers.is_empty() {
            device.cmd_bind_vertex_buffers(buffer, 0, &vertex_buffers, &offsets);
        }
        let (count, instances) = (request.count, request.instances);
        match (&objects.index_buffer, &request.indices) {
            (Some(indices), Some((_, width))) => {
                device.cmd_bind_index_buffer(buffer, indices.buffer, 0, *width);
                device.cmd_draw_indexed(buffer, count, instances, 0, request.vertex_offset, 0);
            }
            _ => device.cmd_draw(buffer, count, instances, request.vertex_offset as u32, 0),
        }
        device.cmd_end_rendering(buffer);
    }
    Ok(())
}
