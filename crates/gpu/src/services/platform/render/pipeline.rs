//! Making a pipeline: its modules and the fixed-function state that its key holds.

use ash::vk;

use super::key_parts::Face;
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
        mesh,
        geometry: _,
        pixel: _,
        tables: _,
        streams,
        topology,
        viewport,
        raster,
        depth_test,
        stencil,
        colors,
        depth,
        has_stencil,
        feedback,
    } = key;
    let Raster {
        cull_front,
        cull_back,
        front_clockwise,
        clip_disabled,
        depth_minus_one_to_one,
        depth_clamp,
        depth_bias,
        conservative,
        // Always 2, filled: both renderers refuse the others.
        polygon_mode: _,
    } = *raster;
    let (bindings, attributes) = super::vertex_input::descriptions(streams);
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
    let culled = [
        (cull_front, vk::CullModeFlags::FRONT),
        (cull_back, vk::CullModeFlags::BACK),
    ];
    let cull =
        (culled.into_iter().filter(|it| it.0)).fold(vk::CullModeFlags::NONE, |a, it| a | it.1);
    let [bias, bias_clamp, bias_slope] = depth_bias.unwrap_or([0; 3]).map(f32::from_bits);
    // Every pixel a triangle touches (`PA_SC_CONSERVATIVE_RASTERIZATION_CNTL` `0x6001`).
    let mut over = vk::PipelineRasterizationConservativeStateCreateInfoEXT::default()
        .conservative_rasterization_mode(vk::ConservativeRasterizationModeEXT::OVERESTIMATE);
    let mut raster = vk::PipelineRasterizationStateCreateInfo::default()
        .depth_bias_enable(depth_bias.is_some())
        .depth_bias_constant_factor(bias)
        .depth_bias_clamp(bias_clamp)
        .depth_bias_slope_factor(bias_slope)
        .polygon_mode(vk::PolygonMode::FILL)
        .cull_mode(cull)
        .front_face(match front_clockwise {
            true => vk::FrontFace::CLOCKWISE,
            false => vk::FrontFace::COUNTER_CLOCKWISE,
        })
        .depth_clamp_enable(true)
        .line_width(1.0)
        .push_next(&mut clipping);
    if conservative {
        context.supported.extras.require_conservative()?;
        raster = raster.push_next(&mut over);
    }
    let multisample = vk::PipelineMultisampleStateCreateInfo::default()
        .rasterization_samples(vk::SampleCountFlags::TYPE_1);
    let (attachments, formats) = super::blend_states::attachments(context, colors)?;
    let blending = vk::PipelineColorBlendStateCreateInfo::default().attachments(&attachments);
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
        .color_attachment_formats(&formats)
        .depth_attachment_format(depth.unwrap_or(none))
        .stencil_attachment_format(stencil_format.unwrap_or(none));
    let loops = [
        (
            feedback.0,
            vk::PipelineCreateFlags::COLOR_ATTACHMENT_FEEDBACK_LOOP_EXT,
        ),
        (
            feedback.1,
            vk::PipelineCreateFlags::DEPTH_STENCIL_ATTACHMENT_FEEDBACK_LOOP_EXT,
        ),
    ];
    let flags = loops
        .iter()
        .filter(|(on, _)| *on)
        .fold(vk::PipelineCreateFlags::empty(), |all, it| all | it.1);
    let mut info = vk::GraphicsPipelineCreateInfo::default().flags(flags);
    // A mesh pipeline makes its primitives itself, and has neither.
    if !mesh {
        info = info
            .vertex_input_state(&vertex_input)
            .input_assembly_state(&assembly);
    }
    let info = [info
        .stages(&stages)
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
