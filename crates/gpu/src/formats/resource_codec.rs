//! A compiled module's `ResourcePlan` as words (`model/words.rs`), for the module store. Every
//! struct is taken apart whole, never with `..`: a field the translator gains doesn't compile
//! here until it is kept, and the translator's sources are in the store's version, so a
//! record of an older layout is never read (`build.rs`).

use shader::{DrawWord, ImageShape, ResourcePlan, ValueId, VertexInput, WordPath};

use crate::model::words::{WordReader, WordWriter};

pub(crate) type Read<T> = Result<T, String>;

pub(crate) fn put_path(out: &mut WordWriter, path: &WordPath) {
    let WordPath { register, hops } = path;
    out.word(u32::from(*register));
    out.words(hops);
}

pub(crate) fn take_path(input: &mut WordReader) -> Read<WordPath> {
    let register = input.word()?;
    let register = u8::try_from(register).map_err(|_| format!("register {register}"))?;
    Ok(WordPath {
        register,
        hops: input.words()?,
    })
}

pub(crate) fn put_shape(out: &mut WordWriter, shape: ImageShape) {
    out.word(match shape {
        ImageShape::Line => 0,
        ImageShape::LineLayers => 1,
        ImageShape::Plane => 2,
        ImageShape::Layers => 3,
        ImageShape::Volume => 4,
    });
}

pub(crate) fn take_shape(input: &mut WordReader) -> Read<ImageShape> {
    Ok(match input.word()? {
        0 => ImageShape::Line,
        1 => ImageShape::LineLayers,
        2 => ImageShape::Plane,
        3 => ImageShape::Layers,
        4 => ImageShape::Volume,
        other => return Err(format!("image shape {other}")),
    })
}

/// Each item, after their count.
pub(crate) fn put_list<T>(out: &mut WordWriter, items: &[T], put: impl Fn(&mut WordWriter, &T)) {
    out.count(items.len());
    items.iter().for_each(|item| put(out, item));
}

pub(crate) fn take_list<T>(
    input: &mut WordReader,
    take: impl Fn(&mut WordReader) -> Read<T>,
) -> Read<Vec<T>> {
    let count = input.count()?;
    (0..count).map(|_| take(input)).collect()
}

fn put_fixed<const N: usize>(out: &mut WordWriter, words: &[u32; N]) {
    words.iter().for_each(|word| out.word(*word));
}

fn take_fixed<const N: usize>(input: &mut WordReader) -> Read<[u32; N]> {
    let mut words = [0; N];
    for word in &mut words {
        *word = input.word()?;
    }
    Ok(words)
}

pub(crate) fn put_descriptor<const N: usize>(out: &mut WordWriter, descriptor: &Option<[u32; N]>) {
    out.flag(descriptor.is_some());
    put_fixed(out, &descriptor.unwrap_or([0; N]));
}

pub(crate) fn take_descriptor<const N: usize>(input: &mut WordReader) -> Read<Option<[u32; N]>> {
    let present = input.flag()?;
    let words = take_fixed(input)?;
    Ok(present.then_some(words))
}

pub(crate) fn put_values<const N: usize>(out: &mut WordWriter, values: &[ValueId; N]) {
    put_fixed(out, &values.map(|it| it.0));
}

pub(crate) fn take_values<const N: usize>(input: &mut WordReader) -> Read<[ValueId; N]> {
    Ok(take_fixed::<N>(input)?.map(ValueId))
}

/// Every list of the plan, in its field order.
pub(crate) fn put_plan(out: &mut WordWriter, plan: &ResourcePlan) {
    let ResourcePlan {
        buffers,
        images,
        samplers,
        fetched,
        built,
        built_images,
        table_images,
        table_samplers,
        words,
        words_binding,
        guest_map,
        thread_limits,
        offsets,
        vertex_inputs,
        untyped,
    } = plan;
    use super::{resource_built as made, resource_parts as parts};
    put_list(out, buffers, parts::put_buffer);
    put_list(out, images, parts::put_image);
    put_list(out, samplers, parts::put_sampler);
    put_list(out, fetched, parts::put_fetched);
    put_list(out, built, made::put_built);
    put_list(out, built_images, made::put_built_image);
    put_list(out, table_images, made::put_table_image);
    put_list(out, table_samplers, made::put_table_sampler);
    put_list(out, words, |out, word: &DrawWord| {
        let DrawWord { location, index } = word;
        put_path(out, location);
        out.word(*index);
    });
    out.optional(*words_binding);
    out.optional(*guest_map);
    out.optional(*thread_limits);
    out.optional(*offsets);
    put_list(out, vertex_inputs, |out, input: &VertexInput| {
        let VertexInput {
            location,
            fetch_index,
        } = input;
        out.word(u32::from(*location));
        out.word(u32::from(*fetch_index));
    });
    put_list(out, untyped, put_path);
}

fn byte(input: &mut WordReader) -> Read<u8> {
    let word = input.word()?;
    u8::try_from(word).map_err(|_| format!("{word} is not a byte"))
}

pub(crate) fn take_plan(input: &mut WordReader) -> Read<ResourcePlan> {
    use super::{resource_built as made, resource_parts as parts};
    Ok(ResourcePlan {
        buffers: take_list(input, parts::take_buffer)?,
        images: take_list(input, parts::take_image)?,
        samplers: take_list(input, parts::take_sampler)?,
        fetched: take_list(input, parts::take_fetched)?,
        built: take_list(input, made::take_built)?,
        built_images: take_list(input, made::take_built_image)?,
        table_images: take_list(input, made::take_table_image)?,
        table_samplers: take_list(input, made::take_table_sampler)?,
        words: take_list(input, |input| {
            let location = take_path(input)?;
            let index = input.word()?;
            Ok(DrawWord { location, index })
        })?,
        words_binding: input.optional()?,
        guest_map: input.optional()?,
        thread_limits: input.optional()?,
        offsets: input.optional()?,
        vertex_inputs: take_list(input, |input| {
            let location = byte(input)?;
            let fetch_index = byte(input)?;
            Ok(VertexInput {
                location,
                fetch_index,
            })
        })?,
        untyped: take_list(input, take_path)?,
    })
}
