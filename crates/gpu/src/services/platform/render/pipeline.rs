//! Making a pipeline: its modules and the fixed-function state that its key holds.

use ash::vk;

use super::key_parts::{Face, Stream};
use super::pipeline_key::PipelineKey;
use crate::constants::ENTRY_POINT;
use crate::model::Error;
use crate::model::pipeline_state::Raster;
use crate::services::platform::context::{Context, vk_error};
use crate::services::platform::depth_clamp::{ClampInfo, Range};

fn compare(number: u32) -> vk::CompareOp {
    // The register's compare numbers are Vulkan's: never, less, equal, less or equal,
    // greater, not equal, greater or equal, always.
    vk::CompareOp::from_raw(number as i32 & 7)
}

fn face((operations, compare, numbers): &Face) -> vk::StencilOpState {
    let [fail_op, pass_op, depth_fail_op] = *operations;
    let [compare_mask, write_mask, reference] = *numbers;
    vk::StencilOpState {
        fail_op,
        pass_op,
        depth_fail_op,
        compare_op: *compare,
        compare_mask,
        write_mask,
        reference,
    }
}

pub(super) fn create(
    context: &Context,
    key: &PipelineKey,
    layout: vk::PipelineLayout,
    modules: &[(vk::ShaderStageFlags, vk::ShaderModule)],
) -> Result<vk::Pipeline, Error> {
    let stage = |(flag, module): &(vk::ShaderStageFlags, vk::ShaderModule)| {
        let info = vk::PipelineShaderStageCreateInfo::default();
        info.stage(*flag).module(*module).name(ENTRY_POINT)
    };
    let stages: Vec<_> = modules.iter().map(stage).collect();
    // **Every field is named, never `..`**: one that is added to the key doesn't compile
    // until it's here, and one that is here and isn't used is a warning, which the gate
    // refuses. A new one belongs in the state below.
    let PipelineKey {
        // Made into `modules` and `layout` (`layouts`).
        vertex: _,
        geometry: _,
        pixel: _,
        streams,
        topology,
        viewport,
        raster,
        blend_enabled,
        write_mask,
        blend_factors,
        blend_functions,
        depth_test,
        stencil,
        color,
        depth,
        has_stencil,
    } = key;
    let Raster {
        cull_front,
        cull_back,
        front_clockwise,
        clip_disabled,
        depth_minus_one_to_one,
        depth_clamp,
        // Always 2, filled: both renderers refuse the others.
        polygon_mode: _,
    } = *raster;
    let (mut bindings, mut attributes) = (Vec::new(), Vec::new());
    for (binding, stream) in (0..).zip(streams) {
        let Stream {
            location,
            format,
            stride,
            offset,
            per_instance,
        } = *stream;
        let rate = match per_instance {
            true => vk::VertexInputRate::INSTANCE,
            false => vk::VertexInputRate::VERTEX,
        };
        let buffer = vk::VertexInputBindingDescription::default().binding(binding);
        bindings.push(buffer.stride(stride).input_rate(rate));
        let attribute = vk::VertexInputAttributeDescription::default().binding(binding);
        attributes.push(attribute.location(location).format(format).offset(offset));
    }
    let vertex_input = vk::PipelineVertexInputStateCreateInfo::default()
        .vertex_binding_descriptions(&bindings)
        .vertex_attribute_descriptions(&attributes);
    let assembly = vk::PipelineInputAssemblyStateCreateInfo::default().topology(*topology);
    let [x, y, width, height, min_depth, max_depth] = viewport.map(f32::from_bits);
    let viewports = [vk::Viewport {
        x,
        y,
        width,
        height,
        min_depth,
        max_depth,
    }];
    let mut clip_range = vk::PipelineViewportDepthClipControlCreateInfoEXT::default()
        .negative_one_to_one(depth_minus_one_to_one);
    let clamp_range = depth_clamp.map(Range::new);
    let mut clamp = clamp_range.as_ref().map(ClampInfo::new);
    if clamp.is_some() && !context.supported.depth_clamp_control {
        let what = "a depth clamp of its own, without VK_EXT_depth_clamp_control";
        return Err(Error::Unsupported(what.to_owned()));
    }
    let mut viewport = vk::PipelineViewportStateCreateInfo::default()
        .viewports(&viewports)
        .scissor_count(1)
        .push_next(&mut clip_range);
    if let Some(clamp) = &mut clamp {
        viewport = viewport.push_next(clamp);
    }
    // Depth is always clamped, to the viewport's range unless the draw has its own; clipping
    // at the near and far planes is the title's choice.
    let mut clipping = vk::PipelineRasterizationDepthClipStateCreateInfoEXT::default()
        .depth_clip_enable(!clip_disabled);
    let mut cull = vk::CullModeFlags::NONE;
    if cull_front {
        cull |= vk::CullModeFlags::FRONT;
    }
    if cull_back {
        cull |= vk::CullModeFlags::BACK;
    }
    let raster = vk::PipelineRasterizationStateCreateInfo::default()
        .polygon_mode(vk::PolygonMode::FILL)
        .cull_mode(cull)
        .front_face(match front_clockwise {
            true => vk::FrontFace::CLOCKWISE,
            false => vk::FrontFace::COUNTER_CLOCKWISE,
        })
        .depth_clamp_enable(true)
        .line_width(1.0)
        .push_next(&mut clipping);
    let multisample = vk::PipelineMultisampleStateCreateInfo::default()
        .rasterization_samples(vk::SampleCountFlags::TYPE_1);
    let [color_source, color_target, alpha_source, alpha_target] = *blend_factors;
    let attachments = [vk::PipelineColorBlendAttachmentState::default()
        .blend_enable(*blend_enabled)
        .src_color_blend_factor(color_source)
        .dst_color_blend_factor(color_target)
        .color_blend_op(blend_functions[0])
        .src_alpha_blend_factor(alpha_source)
        .dst_alpha_blend_factor(alpha_target)
        .alpha_blend_op(blend_functions[1])
        .color_write_mask(vk::ColorComponentFlags::from_raw(*write_mask))];
    let formats = color.as_slice();
    let blending =
        vk::PipelineColorBlendStateCreateInfo::default().attachments(&attachments[..formats.len()]);
    let (test, write, comparison) = *depth_test;
    let faces = stencil.as_ref().map(|faces| faces.each_ref().map(face));
    let [front, back] = faces.unwrap_or_default();
    let depth_state = vk::PipelineDepthStencilStateCreateInfo::default()
        .depth_test_enable(test)
        .depth_write_enable(write)
        .depth_compare_op(compare(comparison))
        .stencil_test_enable(stencil.is_some())
        .front(front)
        .back(back);
    let changing = [vk::DynamicState::SCISSOR, vk::DynamicState::BLEND_CONSTANTS];
    let dynamic = vk::PipelineDynamicStateCreateInfo::default().dynamic_states(&changing);
    let none = vk::Format::UNDEFINED;
    let stencil_format = depth.filter(|_| *has_stencil);
    let mut rendering = vk::PipelineRenderingCreateInfo::default()
        .color_attachment_formats(formats)
        .depth_attachment_format(depth.unwrap_or(none))
        .stencil_attachment_format(stencil_format.unwrap_or(none));
    let info = [vk::GraphicsPipelineCreateInfo::default()
        .stages(&stages)
        .vertex_input_state(&vertex_input)
        .input_assembly_state(&assembly)
        .viewport_state(&viewport)
        .rasterization_state(&raster)
        .multisample_state(&multisample)
        .color_blend_state(&blending)
        .depth_stencil_state(&depth_state)
        .dynamic_state(&dynamic)
        .layout(layout)
        .push_next(&mut rendering)];
    let cache = context.pipeline_cache.handle();
    // SAFETY: every pointed-to state struct lives until the call returns; the modules and
    // layout are live; dynamic rendering was enabled at device creation.
    let created = unsafe { context.device.create_graphics_pipelines(cache, &info, None) }
        .map_err(|(_, error)| vk_error("graphics-pipeline creation", error))?;
    created
        .first()
        .copied()
        .ok_or_else(|| Error::Driver("pipeline creation returned no pipeline".into()))
}
