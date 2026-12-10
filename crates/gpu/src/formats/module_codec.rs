//! A gfx7 draw module (`renderer/modules.rs`) as the module store keeps it: what a draw needs
//! of its compile, with no descriptor's own words (a module never keeps the draw's).

use shader::{ResourcePlan, TexelNumber, WaveEntry, WaveImage, WaveModule};

use super::resource_codec::{
    Read, put_list, put_path, put_plan, put_shape, take_list, take_path, take_plan, take_shape,
};
use crate::model::words::{WordReader, WordWriter};

/// What a draw module keeps of its compile.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct DrawModule {
    pub resources: ResourcePlan,
    pub gds: Option<u32>,
    pub writes_color: bool,
    pub spirv: Vec<u32>,
    pub inputs: Vec<u32>,
}

pub(crate) fn encode_draw(module: &DrawModule) -> Vec<u8> {
    let DrawModule {
        resources,
        gds,
        writes_color,
        spirv,
        inputs,
    } = module;
    let mut out = WordWriter::default();
    put_plan(&mut out, resources);
    out.optional(*gds);
    out.flag(*writes_color);
    out.words(spirv);
    out.words(inputs);
    out.into_bytes()
}

pub(crate) fn decode_draw(bytes: &[u8]) -> Read<DrawModule> {
    let mut input = WordReader::new(bytes)?;
    let module = DrawModule {
        resources: take_plan(&mut input)?,
        gds: input.optional()?,
        writes_color: input.flag()?,
        spirv: input.words()?,
        inputs: input.words()?,
    };
    input.finish()?;
    Ok(module)
}

fn put_number(out: &mut WordWriter, number: TexelNumber) {
    out.word(match number {
        TexelNumber::Float => 0,
        TexelNumber::Unsigned => 1,
        TexelNumber::Signed => 2,
    });
}

fn take_number(input: &mut WordReader) -> Read<TexelNumber> {
    Ok(match input.word()? {
        0 => TexelNumber::Float,
        1 => TexelNumber::Unsigned,
        2 => TexelNumber::Signed,
        other => return Err(format!("texel number {other}")),
    })
}

fn put_image(out: &mut WordWriter, image: &WaveImage) {
    let WaveImage {
        binding,
        texture,
        short,
        shape,
        sampler,
        stored,
        number,
    } = image;
    out.word(*binding);
    put_path(out, texture);
    out.flag(*short);
    put_shape(out, *shape);
    out.flag(sampler.is_some());
    if let Some(sampler) = sampler {
        put_path(out, sampler);
    }
    out.flag(*stored);
    put_number(out, *number);
}

fn take_image(input: &mut WordReader) -> Read<WaveImage> {
    Ok(WaveImage {
        binding: input.word()?,
        texture: take_path(input)?,
        short: input.flag()?,
        shape: take_shape(input)?,
        sampler: match input.flag()? {
            true => Some(take_path(input)?),
            false => None,
        },
        stored: input.flag()?,
        number: take_number(input)?,
    })
}

/// A wave-model module (`renderer/compute_wave.rs`), whole.
pub(crate) fn encode_wave(module: &WaveModule) -> Vec<u8> {
    let WaveModule {
        spirv,
        entry,
        uses_gds,
        shared_bytes,
        images,
        writes_memory,
    } = module;
    let WaveEntry {
        user_sgprs,
        group_ids,
        thread_ids,
        lds_bytes,
        group,
    } = entry;
    let mut out = WordWriter::default();
    out.words(spirv);
    out.word(*user_sgprs);
    group_ids.iter().for_each(|it| out.flag(*it));
    out.word(*thread_ids);
    out.word(*lds_bytes);
    group.iter().for_each(|it| out.word(*it));
    out.flag(*uses_gds);
    out.word(*shared_bytes);
    put_list(&mut out, images, put_image);
    out.flag(*writes_memory);
    out.into_bytes()
}

pub(crate) fn decode_wave(bytes: &[u8]) -> Read<WaveModule> {
    let mut input = WordReader::new(bytes)?;
    let spirv = input.words()?;
    let user_sgprs = input.word()?;
    let group_ids = [input.flag()?, input.flag()?, input.flag()?];
    let thread_ids = input.word()?;
    let lds_bytes = input.word()?;
    let group = [input.word()?, input.word()?, input.word()?];
    let module = WaveModule {
        spirv,
        entry: WaveEntry {
            user_sgprs,
            group_ids,
            thread_ids,
            lds_bytes,
            group,
        },
        uses_gds: input.flag()?,
        shared_bytes: input.word()?,
        images: take_list(&mut input, take_image)?,
        writes_memory: input.flag()?,
    };
    input.finish()?;
    Ok(module)
}

#[cfg(test)]
#[path = "tests/module_codec.rs"]
mod tests;
