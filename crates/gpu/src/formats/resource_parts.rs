//! The resources a draw reads at a place (`resource_codec.rs`): V#s, T#s, S#s and formatted
//! loads, taken apart whole.

use shader::{BufferResource, FetchedResource, ImageResource, SamplerResource, ValueId};

use super::resource_codec::{
    Read, put_descriptor, put_path, put_shape, take_descriptor, take_path, take_shape,
};
use crate::model::words::{WordReader, WordWriter};

fn value(input: &mut WordReader) -> Read<ValueId> {
    Ok(ValueId(input.word()?))
}

pub(super) fn put_buffer(out: &mut WordWriter, it: &BufferResource) {
    let BufferResource {
        value,
        location,
        stored,
        descriptor,
        descriptor_set,
        binding,
    } = it;
    out.word(value.0);
    put_path(out, location);
    out.flag(*stored);
    put_descriptor(out, descriptor);
    out.word(*descriptor_set);
    out.word(*binding);
}

pub(super) fn take_buffer(input: &mut WordReader) -> Read<BufferResource> {
    Ok(BufferResource {
        value: value(input)?,
        location: take_path(input)?,
        stored: input.flag()?,
        descriptor: take_descriptor(input)?,
        descriptor_set: input.word()?,
        binding: input.word()?,
    })
}

pub(super) fn put_image(out: &mut WordWriter, it: &ImageResource) {
    let ImageResource {
        value,
        location,
        short_descriptor,
        shape,
        stored,
        own_pixel,
        descriptor,
        descriptor_set,
        binding,
    } = it;
    out.word(value.0);
    put_path(out, location);
    out.flag(*short_descriptor);
    put_shape(out, *shape);
    out.flag(*stored);
    out.flag(*own_pixel);
    put_descriptor(out, descriptor);
    out.word(*descriptor_set);
    out.word(*binding);
}

pub(super) fn take_image(input: &mut WordReader) -> Read<ImageResource> {
    Ok(ImageResource {
        value: value(input)?,
        location: take_path(input)?,
        short_descriptor: input.flag()?,
        shape: take_shape(input)?,
        stored: input.flag()?,
        own_pixel: input.flag()?,
        descriptor: take_descriptor(input)?,
        descriptor_set: input.word()?,
        binding: input.word()?,
    })
}

pub(super) fn put_sampler(out: &mut WordWriter, it: &SamplerResource) {
    let SamplerResource {
        value,
        location,
        descriptor,
        descriptor_set,
        binding,
    } = it;
    out.word(value.0);
    put_path(out, location);
    put_descriptor(out, descriptor);
    out.word(*descriptor_set);
    out.word(*binding);
}

pub(super) fn take_sampler(input: &mut WordReader) -> Read<SamplerResource> {
    Ok(SamplerResource {
        value: value(input)?,
        location: take_path(input)?,
        descriptor: take_descriptor(input)?,
        descriptor_set: input.word()?,
        binding: input.word()?,
    })
}

pub(super) fn put_fetched(out: &mut WordWriter, it: &FetchedResource) {
    let FetchedResource {
        value,
        load,
        descriptor_set,
        binding,
        first_word,
    } = it;
    for word in [value.0, *load, *descriptor_set, *binding, *first_word] {
        out.word(word);
    }
}

pub(super) fn take_fetched(input: &mut WordReader) -> Read<FetchedResource> {
    Ok(FetchedResource {
        value: value(input)?,
        load: input.word()?,
        descriptor_set: input.word()?,
        binding: input.word()?,
        first_word: input.word()?,
    })
}
