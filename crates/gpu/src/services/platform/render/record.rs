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
    for address in &objects.sampled_targets {
        if *address == request.color.address {
            return Err(Error::Unsupported(format!(
                "a draw that samples its own colour target at {address:#x}"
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
    let attachment = Layout::COLOR_ATTACHMENT_OPTIMAL;
    let (view, fresh) = prepare(targets, buffer, request.color.address, attachment, true)?;
    let load = |clear: bool| match clear {
        true => vk::AttachmentLoadOp::CLEAR,
        false => vk::AttachmentLoadOp::LOAD,
    };
    // A target nothing drew into starts as zeros.
    let colors = [vk::RenderingAttachmentInfo::default()
        .image_view(view)
        .image_layout(attachment)
        .load_op(load(fresh))
        .store_op(vk::AttachmentStoreOp::STORE)];
    let extent = vk::Extent2D {
        width: request.color.width,
        height: request.color.height,
    };
    let mut rendering = vk::RenderingInfo::default()
        .render_area(vk::Rect2D::default().extent(extent))
        .layer_count(1)
        .color_attachments(&colors);
    let depth_info;
    if let Some(depth) = &request.depth {
        let layout = Layout::DEPTH_STENCIL_ATTACHMENT_OPTIMAL;
        let (view, fresh) = prepare(targets, buffer, depth.target.address, layout, true)?;
        let value = vk::ClearValue {
            depth_stencil: vk::ClearDepthStencilValue {
                depth: depth.clear.unwrap_or(0.0),
                stencil: 0,
            },
        };
        depth_info = vk::RenderingAttachmentInfo::default()
            .image_view(view)
            .image_layout(layout)
            .load_op(load(fresh || depth.clear.is_some()))
            .store_op(vk::AttachmentStoreOp::STORE)
            .clear_value(value);
        rendering = rendering.depth_attachment(&depth_info);
    }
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
