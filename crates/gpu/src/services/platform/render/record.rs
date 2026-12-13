//! Recording one draw: target layouts, the render pass over the targets and
//! the draw call itself. A draw may continue the batch's open pass (`pass.rs`).

use std::collections::HashMap;

use ash::vk;

use super::Target;
use super::attach::{attach, attachment};
use super::objects::DrawObjects;
use super::pass::{Pass, PassKey, counts};
use crate::model::Error;
use crate::services::renderer::request::DrawRequest;

pub(super) fn missing(address: u64) -> Error {
    Error::Driver(format!("no render target at {address:#x}"))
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

/// The depth target the draw samples read-only while it is attached, on a device with an
/// attachment feedback loop.
pub(super) fn read_depth(request: &DrawRequest, objects: &DrawObjects) -> Option<u64> {
    let feedback_loop = objects.context.supported.feedback_loop;
    objects.sampled_depth(request).filter(|_| feedback_loop)
}

/// The colour targets at their export indexes, then the depth target: address, drawn level and
/// usual layout.
type Attached = Vec<(Option<usize>, (u64, Option<vk::ImageView>), vk::ImageLayout)>;

fn attached(
    request: &DrawRequest,
    objects: &DrawObjects,
    targets: &HashMap<u64, Target>,
) -> Attached {
    use vk::ImageLayout as Layout;
    let levels = &objects.attachments;
    let mut all: Attached = (request.colors.iter().zip(levels))
        .map(|(color, level)| {
            let at = (color.target.address, *level);
            (
                Some(color.index as usize),
                at,
                Layout::COLOR_ATTACHMENT_OPTIMAL,
            )
        })
        .collect();
    if let Some(depth) = &request.depth {
        let usual = match read_depth(request, objects).and_then(|it| targets.get(&it)) {
            Some(target) => target.depth_read_layout(),
            None => Layout::DEPTH_STENCIL_ATTACHMENT_OPTIMAL,
        };
        let level = levels.get(request.colors.len()).copied().flatten();
        all.push((None, (depth.target.address, level), usual));
    }
    all
}

/// The pass the draw renders in, changing nothing.
fn key(
    request: &DrawRequest,
    all: &Attached,
    targets: &HashMap<u64, Target>,
) -> Result<PassKey, Error> {
    let places = request.colors.iter().map(|it| it.index as usize + 1).max();
    let mut key = PassKey {
        colors: vec![None; places.unwrap_or(0)],
        depth: None,
        extent: (request.extent.width, request.extent.height),
    };
    for (index, at, usual) in all {
        let (view, layout) = attachment(targets, *at, *usual)?;
        match index {
            Some(index) => key.colors[*index] = Some((view, layout)),
            None => {
                let stencil = request
                    .depth
                    .as_ref()
                    .is_some_and(|it| it.target.has_stencil());
                key.depth = Some((view, layout, stencil));
            }
        }
    }
    Ok(key)
}

/// Records a draw that `check` allowed, in the open pass when it continues it.
pub(super) fn draw(
    device: &ash::Device,
    buffer: vk::CommandBuffer,
    request: &DrawRequest,
    objects: &DrawObjects,
    targets: &mut HashMap<u64, Target>,
    pass: &mut Pass,
) -> Result<(), Error> {
    let all = attached(request, objects, targets);
    let key = key(request, &all, targets)?;
    let continued = pass.continues(&key, request, objects, targets);
    super::pass::causes::count(|| pass.cause(&key, request, objects, targets));
    let cause = || pass.cause(&key, request, objects, targets);
    super::pass::causes::list(cause, request, objects);
    if !continued {
        pass.close(device, buffer);
        super::record_draw::prepare(
            device,
            buffer,
            request,
            objects,
            targets,
            #[cfg(target_os = "macos")]
            pass.1.as_deref_mut(),
        )?;
    }
    // A target has its zeros, all of them, from when it was made (`RenderDevice::ensure`).
    let barrier = (!continued).then_some(buffer);
    let (unchanged, kept) = (request.unchanged_depth(), request.unchanged_colors());
    for (_, at, usual) in &all {
        let changed = Some(at.0) != unchanged && !kept.contains(&at.0);
        attach(targets, barrier, (*at, changed), *usual)?;
    }
    let attachment = |(view, layout): (vk::ImageView, vk::ImageLayout)| {
        vk::RenderingAttachmentInfo::default()
            .image_view(view)
            .image_layout(layout)
            .load_op(vk::AttachmentLoadOp::LOAD)
            .store_op(vk::AttachmentStoreOp::STORE)
    };
    // A place no output has is no attachment (a null view), as the pipeline has no format there.
    let colors: Vec<_> = (key.colors.iter())
        .map(|it| it.map(attachment).unwrap_or_default())
        .collect();
    let mut rendering = vk::RenderingInfo::default()
        .render_area(vk::Rect2D::default().extent(request.extent))
        .layer_count(1)
        .color_attachments(&colors);
    let depth_info = key
        .depth
        .map(|(view, layout, _)| attachment((view, layout)));
    if let (Some(info), Some((_, _, stencil))) = (&depth_info, key.depth) {
        rendering = rendering.depth_attachment(info);
        if stencil {
            rendering = rendering.stencil_attachment(info);
        }
    }
    if !continued {
        if let Some(count) = &objects.rectangles {
            count.begin(buffer);
        }
        if let Some(samples) = &objects.samples {
            samples.begin(buffer);
        }
        #[cfg(target_os = "macos")]
        let start = super::recorder_map::stamp(pass);
        // SAFETY: the buffer is recording outside rendering; the views and the arrays above
        // outlive the call; the targets are in the layouts the attachments name.
        unsafe { device.cmd_begin_rendering(buffer, &rendering) };
        #[cfg(target_os = "macos")]
        if let Some(map) = &mut pass.1 {
            map.open(start, request.extent);
        }
    }
    pass.opened(key, request, objects);
    #[cfg(target_os = "macos")]
    let start = super::recorder_map::stamp(pass);
    super::record_draw::commands(device, buffer, request, objects, pass)?;
    #[cfg(target_os = "macos")]
    if let Some(map) = &mut pass.1 {
        map.record_draw(start, request, objects, continued);
    }
    if counts(objects) {
        pass.close(device, buffer);
        if let Some(samples) = &objects.samples {
            samples.end(buffer);
        }
        if let Some(count) = &objects.rectangles {
            count.end(buffer);
        }
    }
    Ok(())
}
