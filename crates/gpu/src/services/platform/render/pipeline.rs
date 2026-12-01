//! The draw's pipeline: the two modules and the fixed-function state the registers decoded to.

use ash::vk;

use super::objects::DrawObjects;
use crate::constants::{ENTRY_POINT, SPIRV_MAGIC};
use crate::model::Error;
use crate::services::platform::context::vk_error;
use crate::services::renderer::request::DrawRequest;

fn compare(number: u32) -> vk::CompareOp {
    // The register's compare numbers are Vulkan's: never, less, equal, less or equal,
    // greater, not equal, greater or equal, always.
    vk::CompareOp::from_raw(number as i32 & 7)
}

impl DrawObjects {
    fn module(&mut self, spirv: &[u32], stage: &'static str) -> Result<vk::ShaderModule, Error> {
        if spirv.first().copied() != Some(SPIRV_MAGIC) {
            return Err(Error::Shader(format!("{stage} module has no SPIR-V magic")));
        }
        let info = vk::ShaderModuleCreateInfo::default().code(spirv);
        // SAFETY: the words are aligned and live through the call; released in Drop.
        let module = unsafe { self.context.device.create_shader_module(&info, None) }
            .map_err(|error| vk_error("shader-module creation", error))?;
        self.modules.push(module);
        Ok(module)
    }

    pub(super) fn create_pipeline(&mut self, request: &DrawRequest) -> Result<(), Error> {
        let stages = [
            (
                vk::ShaderStageFlags::VERTEX,
                self.module(&request.vertex.spirv, "vertex")?,
            ),
            (
                vk::ShaderStageFlags::FRAGMENT,
                self.module(&request.pixel.spirv, "pixel")?,
            ),
        ]
        .map(|(stage, module)| {
            vk::PipelineShaderStageCreateInfo::default()
                .stage(stage)
                .module(module)
                .name(ENTRY_POINT)
        });
        let streams = request.streams.iter().enumerate();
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
        let assembly =
            vk::PipelineInputAssemblyStateCreateInfo::default().topology(request.topology);
        let view = &request.viewport;
        let viewports = [vk::Viewport {
            x: view.x,
            y: view.y,
            width: view.width,
            height: view.height,
            min_depth: view.min_depth,
            max_depth: view.max_depth,
        }];
        let area = &request.scissor;
        let scissors = [vk::Rect2D {
            offset: vk::Offset2D {
                x: area.left,
                y: area.top,
            },
            extent: vk::Extent2D {
                width: (area.right - area.left) as u32,
                height: (area.bottom - area.top) as u32,
            },
        }];
        let viewport = vk::PipelineViewportStateCreateInfo::default()
            .viewports(&viewports)
            .scissors(&scissors);
        let mut cull = vk::CullModeFlags::NONE;
        if request.raster.cull_front {
            cull |= vk::CullModeFlags::FRONT;
        }
        if request.raster.cull_back {
            cull |= vk::CullModeFlags::BACK;
        }
        let raster = vk::PipelineRasterizationStateCreateInfo::default()
            .polygon_mode(vk::PolygonMode::FILL)
            .cull_mode(cull)
            .front_face(if request.raster.front_clockwise {
                vk::FrontFace::CLOCKWISE
            } else {
                vk::FrontFace::COUNTER_CLOCKWISE
            })
            .line_width(1.0);
        let multisample = vk::PipelineMultisampleStateCreateInfo::default()
            .rasterization_samples(vk::SampleCountFlags::TYPE_1);
        let blend = &request.blend;
        let [color_source, color_target, alpha_source, alpha_target] = request.blend_factors;
        let attachments = [vk::PipelineColorBlendAttachmentState::default()
            .blend_enable(blend.enabled)
            .src_color_blend_factor(color_source)
            .dst_color_blend_factor(color_target)
            .color_blend_op(request.blend_functions[0])
            .src_alpha_blend_factor(alpha_source)
            .dst_alpha_blend_factor(alpha_target)
            .alpha_blend_op(request.blend_functions[1])
            .color_write_mask(vk::ColorComponentFlags::from_raw(blend.write_mask))];
        let blending = vk::PipelineColorBlendStateCreateInfo::default()
            .attachments(&attachments)
            .blend_constants(request.blend_constants);
        let test = &request.depth_test;
        let depth = vk::PipelineDepthStencilStateCreateInfo::default()
            .depth_test_enable(test.test)
            .depth_write_enable(test.write)
            .depth_compare_op(compare(test.compare));
        let formats = [request.color.format];
        let depth_format = request
            .depth
            .map_or(vk::Format::UNDEFINED, |depth| depth.target.format);
        let mut rendering = vk::PipelineRenderingCreateInfo::default()
            .color_attachment_formats(&formats)
            .depth_attachment_format(depth_format);
        let info = [vk::GraphicsPipelineCreateInfo::default()
            .stages(&stages)
            .vertex_input_state(&vertex_input)
            .input_assembly_state(&assembly)
            .viewport_state(&viewport)
            .rasterization_state(&raster)
            .multisample_state(&multisample)
            .color_blend_state(&blending)
            .depth_stencil_state(&depth)
            .layout(self.layout)
            .push_next(&mut rendering)];
        let none = vk::PipelineCache::null();
        // SAFETY: every pointed-to state struct lives until the call returns; the modules and
        // layout are live; dynamic rendering was enabled at device creation.
        let created = unsafe {
            self.context
                .device
                .create_graphics_pipelines(none, &info, None)
        }
        .map_err(|(_, error)| vk_error("graphics-pipeline creation", error))?;
        self.pipeline = created
            .first()
            .copied()
            .ok_or_else(|| Error::Driver("pipeline creation returned no pipeline".into()))?;
        Ok(())
    }
}
