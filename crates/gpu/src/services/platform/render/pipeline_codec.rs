//! A pipeline's key as the module store keeps it (`pipeline_bank.rs`), to build it again at the
//! next boot. Its modules' words are kept once each, by their SHA-256 (`KIND_SPIRV`), and the
//! key names them by it. As in `pipeline_key.rs`, **every field is named, never `..`**, so a
//! field the key gains doesn't compile here until it is kept. A key read back is compared
//! whole with each draw's, so a pipeline built from it is only ever used for that key.

use ash::vk;

use super::key_parts::{Bindings, Color, Face, Stream};
use super::pipeline_key::PipelineKey;
use crate::model::words::{WordReader, WordWriter};
use crate::services::kept::Shared;

type Read<T> = Result<T, String>;

fn put_raw(out: &mut WordWriter, raw: i32) {
    out.word(raw as u32);
}

fn take_raw(input: &mut WordReader) -> Read<i32> {
    Ok(input.word()? as i32)
}

fn put_module(out: &mut WordWriter, words: &Shared<u32>, name: &mut dyn FnMut(&[u32]) -> [u8; 32]) {
    out.bytes(&name(words));
}

fn take_module(
    input: &mut WordReader,
    load: &mut dyn FnMut([u8; 32]) -> Read<Shared<u32>>,
) -> Read<Shared<u32>> {
    let bytes = input.bytes()?;
    let name = <[u8; 32]>::try_from(bytes.as_slice()).map_err(|_| "a module name".to_owned())?;
    load(name)
}

fn put_bindings(out: &mut WordWriter, bindings: &Bindings) {
    out.count(bindings.len());
    for (binding, kind, count) in bindings {
        out.word(*binding);
        put_raw(out, kind.as_raw());
        out.word(*count);
    }
}

fn take_bindings(input: &mut WordReader) -> Read<Bindings> {
    let count = input.count()?;
    let one = |input: &mut WordReader| -> Read<_> {
        let binding = input.word()?;
        let kind = vk::DescriptorType::from_raw(take_raw(input)?);
        Ok((binding, kind, input.word()?))
    };
    (0..count).map(|_| one(input)).collect()
}

fn put_option(out: &mut WordWriter, words: Option<&[u32]>) {
    out.flag(words.is_some());
    if let Some(words) = words {
        words.iter().for_each(|it| out.word(*it));
    }
}

fn take_option<const N: usize>(input: &mut WordReader) -> Read<Option<[u32; N]>> {
    if !input.flag()? {
        return Ok(None);
    }
    let mut words = [0; N];
    for word in &mut words {
        *word = input.word()?;
    }
    Ok(Some(words))
}

fn put_face(out: &mut WordWriter, face: &Face) {
    let (operations, compare, numbers) = face;
    operations.iter().for_each(|it| put_raw(out, it.as_raw()));
    put_raw(out, compare.as_raw());
    numbers.iter().for_each(|it| out.word(*it));
}

fn take_face(input: &mut WordReader) -> Read<Face> {
    let mut operations = [vk::StencilOp::KEEP; 3];
    for operation in &mut operations {
        *operation = vk::StencilOp::from_raw(take_raw(input)?);
    }
    let compare = vk::CompareOp::from_raw(take_raw(input)?);
    Ok((
        operations,
        compare,
        [input.word()?, input.word()?, input.word()?],
    ))
}

fn put_color(out: &mut WordWriter, color: &Color) {
    let Color {
        index,
        format,
        enabled,
        write_mask,
        factors,
        functions,
    } = color;
    out.word(*index);
    put_raw(out, format.as_raw());
    out.flag(*enabled);
    out.word(*write_mask);
    factors.iter().for_each(|it| put_raw(out, it.as_raw()));
    functions.iter().for_each(|it| put_raw(out, it.as_raw()));
}

fn take_color(input: &mut WordReader) -> Read<Color> {
    let (index, format) = (input.word()?, vk::Format::from_raw(take_raw(input)?));
    let (enabled, write_mask) = (input.flag()?, input.word()?);
    let mut factors = [vk::BlendFactor::ZERO; 4];
    for factor in &mut factors {
        *factor = vk::BlendFactor::from_raw(take_raw(input)?);
    }
    let mut functions = [vk::BlendOp::ADD; 2];
    for function in &mut functions {
        *function = vk::BlendOp::from_raw(take_raw(input)?);
    }
    Ok(Color {
        index,
        format,
        enabled,
        write_mask,
        factors,
        functions,
    })
}

fn put_stream(out: &mut WordWriter, stream: &Stream) {
    let Stream {
        location,
        format,
        stride,
        offset,
        per_instance,
    } = stream;
    out.word(*location);
    put_raw(out, format.as_raw());
    out.word(*stride);
    out.word(*offset);
    out.flag(*per_instance);
}

fn take_stream(input: &mut WordReader) -> Read<Stream> {
    Ok(Stream {
        location: input.word()?,
        format: vk::Format::from_raw(take_raw(input)?),
        stride: input.word()?,
        offset: input.word()?,
        per_instance: input.flag()?,
    })
}

#[path = "pipeline_codec_raster.rs"]
mod raster;
use raster::{put_raster, put_table, take_raster, take_table};
#[path = "pipeline_codec_key.rs"]
mod key;
pub(super) use key::{decode, encode};
