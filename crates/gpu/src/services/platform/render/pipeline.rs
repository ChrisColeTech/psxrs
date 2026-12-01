//! Making a pipeline: its modules and the fixed-function state that its key holds.

use ash::vk;

use super::pipeline_key::{Face, PipelineKey};
use crate::constants::ENTRY_POINT;
use crate::model::Error;
use crate::services::platform::context::{Context, vk_error};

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
    let streams = key.streams.iter().enumerate();
    let bindings: Vec<_> = streams
        .clone()
        .map(|(index, stream)| {
            vk::VertexInputBindingDescription::default()
                .binding(index as u32)
                .stride(stream.stride)
                .input_rate(if stream.per_instance {
                    vk::VertexInputRate::INSTANCE
                } else {
                    vk::VertexInputRate::VERTEX
                })
        })
        .collect();
    let attributes: Vec<_> = streams
        .map(|(index, stream)| {
            vk::VertexInputAttributeDescription::default()
                .location(stream.location)
                .binding(index as u32)
                .format(stream.format)
                .offset(stream.offset)
        })
        .collect();
    let vertex_input = vk::PipelineVertexInputStateCreateInfo::default()
        .vertex_binding_descriptions(&bindings)
        .vertex_attribute_descriptions(&attributes);
    let assembly = vk::PipelineInputAssemblyStateCreateInfo::default().topology(key.topology);
    let [x, y, width, height, min_depth, max_depth] = key.viewport.map(f32::from_bits);
    let viewports = [vk::Viewport {
        x,
        y,
        width,
        height,
        min_depth,
        max_depth,
    }];
    let state = &key.raster;
    let mut clip_range = vk::PipelineViewportDepthClipControlCreateInfoEXT::default()
        .negative_one_to_one(state.depth_minus_one_to_one);
    let viewport = vk::PipelineViewportStateCreateInfo::default()
        .viewports(&viewports)
        .scissor_count(1)
        .push_next(&mut clip_range);
    // Depth is always clamped to the viewport's range; clipping at the near and far
    // planes is the title's choice.
    let mut clipping = vk::PipelineRasterizationDepthClipStateCreateInfoEXT::default()
        .depth_clip_enable(!state.clip_disabled);
    let mut cull = vk::CullModeFlags::NONE;
    if state.cull_front {
        cull |= vk::CullModeFlags::FRONT;
    }
    if state.cull_back {
        cull |= vk::CullModeFlags::BACK;
    }
    let raster = vk::PipelineRasterizationStateCreateInfo::default()
        .polygon_mode(vk::PolygonMode::FILL)
        .cull_mode(cull)
        .front_face(match state.front_clockwise {
            true => vk::FrontFace::CLOCKWISE,
            false => vk::FrontFace::COUNTER_CLOCKWISE,
        })
        .depth_clamp_enable(true)
        .line_width(1.0)
        .push_next(&mut clipping);
    let multisample = vk::PipelineMultisampleStateCreateInfo::default()
        .rasterization_samples(vk::SampleCountFlags::TYPE_1);
    let [color_source, color_target, alpha_source, alpha_target] = key.blend_factors;
    let attachments = [vk::PipelineColorBlendAttachmentState::default()
        .blend_enable(key.blend_enabled)
        .src_color_blend_factor(color_source)
        .dst_color_blend_factor(color_target)
        .color_blend_op(key.blend_functions[0])
        .src_alpha_blend_factor(alpha_source)
        .dst_alpha_blend_factor(alpha_target)
        .alpha_blend_op(key.blend_functions[1])
        .color_write_mask(vk::ColorComponentFlags::from_raw(key.write_mask))];
    let formats = key.color.as_slice();
    let blending =
        vk::PipelineColorBlendStateCreateInfo::default().attachments(&attachments[..formats.len()]);
    let (test, write, comparison) = key.depth_test;
    let faces = key.stencil.as_ref();
    let [front, back] = faces.map_or([vk::StencilOpState::default(); 2], |it| {
        it.each_ref().map(face)
    });
    let depth = vk::PipelineDepthStencilStateCreateInfo::default()
        .depth_test_enable(test)
        .depth_write_enable(write)
        .depth_compare_op(compare(comparison))
        .stencil_test_enable(faces.is_some())
        .front(front)
        .back(back);
    let changing = [vk::DynamicState::SCISSOR, vk::DynamicState::BLEND_CONSTANTS];
    let dynamic = vk::PipelineDynamicStateCreateInfo::default().dynamic_states(&changing);
    let none = vk::Format::UNDEFINED;
    let stencil = key.depth.filter(|_| key.has_stencil);
    let mut rendering = vk::PipelineRenderingCreateInfo::default()
        .color_attachment_formats(formats)
        .depth_attachment_format(key.depth.unwrap_or(none))
        .stencil_attachment_format(stencil.unwrap_or(none));
    let info = [vk::GraphicsPipelineCreateInfo::default()
        .stages(&stages)
        .vertex_input_state(&vertex_input)
        .input_assembly_state(&assembly)
        .viewport_state(&viewport)
        .rasterization_state(&raster)
        .multisample_state(&multisample)
        .color_blend_state(&blending)
        .depth_stencil_state(&depth)
        .dynamic_state(&dynamic)
        .layout(layout)
        .push_next(&mut rendering)];
    let none = vk::PipelineCache::null();
    // SAFETY: every pointed-to state struct lives until the call returns; the modules and
    // layout are live; dynamic rendering was enabled at device creation.
    let created = unsafe { context.device.create_graphics_pipelines(none, &info, None) }
        .map_err(|(_, error)| vk_error("graphics-pipeline creation", error))?;
    created
        .first()
        .copied()
        .ok_or_else(|| Error::Driver("pipeline creation returned no pipeline".into()))
}
