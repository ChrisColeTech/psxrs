//! A pipeline key's raster state and bindless table slots as the store keeps them
//! (`pipeline_codec.rs`). Every field is named, never `..`.

use ash::vk;

use super::{Read, put_option, put_raw, take_option, take_raw};
use crate::model::pipeline_state::Raster;
use crate::model::words::{WordReader, WordWriter};
use crate::services::platform::render::key_parts::TableSlot;

pub(super) fn put_raster(out: &mut WordWriter, raster: &Raster) {
    let Raster {
        cull_front,
        cull_back,
        front_clockwise,
        polygon_mode,
        clip_disabled,
        depth_minus_one_to_one,
        depth_clamp,
        depth_bias,
        conservative,
    } = raster;
    for flag in [*cull_front, *cull_back, *front_clockwise] {
        out.flag(flag);
    }
    out.word(*polygon_mode);
    for flag in [*clip_disabled, *depth_minus_one_to_one] {
        out.flag(flag);
    }
    put_option(out, depth_clamp.as_ref().map(|it| &it[..]));
    put_option(out, depth_bias.as_ref().map(|it| &it[..]));
    out.flag(*conservative);
}

pub(super) fn take_raster(input: &mut WordReader) -> Read<Raster> {
    Ok(Raster {
        cull_front: input.flag()?,
        cull_back: input.flag()?,
        front_clockwise: input.flag()?,
        polygon_mode: input.word()?,
        clip_disabled: input.flag()?,
        depth_minus_one_to_one: input.flag()?,
        depth_clamp: take_option(input)?,
        depth_bias: take_option(input)?,
        conservative: input.flag()?,
    })
}

pub(super) fn put_table(out: &mut WordWriter, slot: &TableSlot) {
    let (stage, binding, kind, count) = slot;
    out.word(u32::from(*stage));
    out.word(*binding);
    put_raw(out, kind.as_raw());
    out.word(*count);
}

pub(super) fn take_table(input: &mut WordReader) -> Read<TableSlot> {
    let stage = input.word()?;
    let stage = u8::try_from(stage).map_err(|_| format!("table stage {stage}"))?;
    let binding = input.word()?;
    let kind = vk::DescriptorType::from_raw(take_raw(input)?);
    Ok((stage, binding, kind, input.word()?))
}
