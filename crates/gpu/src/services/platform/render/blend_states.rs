//! A pipeline's colour attachments: each one's blending and format at its export index. A
//! place no output has has no format and writes nothing: the program's export there goes
//! nowhere. More attachments than the device has, or attachments blended differently on a
//! device without `independentBlend`, are refused by name. Both are fixed when the device is
//! made, so reading them here keeps the pipeline a function of its key (`pipeline_key.rs`).

use ash::vk;

use super::key_parts::Color;
use crate::model::Error;
use crate::services::platform::context::Context;

type States = (Vec<vk::PipelineColorBlendAttachmentState>, Vec<vk::Format>);

/// The factors that read the program's second colour output (`dualSrcBlend`).
const SECOND_SOURCE: [vk::BlendFactor; 4] = [
    vk::BlendFactor::SRC1_COLOR,
    vk::BlendFactor::ONE_MINUS_SRC1_COLOR,
    vk::BlendFactor::SRC1_ALPHA,
    vk::BlendFactor::ONE_MINUS_SRC1_ALPHA,
];

pub(super) fn attachments(context: &Context, colors: &[Color]) -> Result<States, Error> {
    let count = colors
        .iter()
        .map(|it| it.index as usize + 1)
        .max()
        .unwrap_or(0);
    let most = context.properties.limits.max_color_attachments;
    if count > most as usize {
        let what = format!("{count} colour attachments, past the device's {most}");
        return Err(Error::Unsupported(what));
    }
    let mut states = vec![vk::PipelineColorBlendAttachmentState::default(); count];
    let mut formats = vec![vk::Format::UNDEFINED; count];
    for color in colors {
        let [color_source, color_target, alpha_source, alpha_target] = color.factors;
        states[color.index as usize] = vk::PipelineColorBlendAttachmentState::default()
            .blend_enable(color.enabled)
            .src_color_blend_factor(color_source)
            .dst_color_blend_factor(color_target)
            .color_blend_op(color.functions[0])
            .src_alpha_blend_factor(alpha_source)
            .dst_alpha_blend_factor(alpha_target)
            .alpha_blend_op(color.functions[1])
            .color_write_mask(vk::ColorComponentFlags::from_raw(color.write_mask));
        formats[color.index as usize] = color.format;
    }
    let same = |it: &vk::PipelineColorBlendAttachmentState| same(it, &states[0]);
    if !context.supported.independent_blend && !states.iter().all(same) {
        let what = "colour targets blended in different ways, or one with no target among \
                    others, on a device without independentBlend";
        return Err(Error::Unsupported(what.to_owned()));
    }
    let second = |it: &Color| {
        it.factors
            .iter()
            .any(|factor| SECOND_SOURCE.contains(factor))
    };
    if !context.supported.dual_source_blend && colors.iter().any(second) {
        let what = "a blend factor of a second source colour on a device without dualSrcBlend";
        return Err(Error::Unsupported(what.to_owned()));
    }
    Ok((states, formats))
}

/// Whether two attachments blend the same way (every field).
fn same(
    one: &vk::PipelineColorBlendAttachmentState,
    other: &vk::PipelineColorBlendAttachmentState,
) -> bool {
    let fields = |it: &vk::PipelineColorBlendAttachmentState| {
        (
            it.blend_enable,
            [it.src_color_blend_factor, it.dst_color_blend_factor],
            [it.src_alpha_blend_factor, it.dst_alpha_blend_factor],
            [it.color_blend_op, it.alpha_blend_op],
            it.color_write_mask,
        )
    };
    fields(one) == fields(other)
}
