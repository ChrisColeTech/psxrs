//! What a draw reads besides its registers: vertex streams by the fetch shader's table, the
//! index buffer, and each stage's buffers, textures, samplers and draw words by its resource
//! plan.

use ash::vk;
use os::GuestAccess;
use shader::{ImageShape, WordPath};

use super::formats;
use super::request::{Bound, TextureSpec, VertexStream};
use super::stages::{self, Stage, words_at};
use super::{attributes, samplers, textures};
use crate::model::descriptors::{BufferView, Sampler, Texture};
use crate::model::texture_format::element;
use crate::model::{Draw, Error, Indices};
use crate::services::measured::{self, Kind};

fn fixed<const N: usize>(words: &[u32]) -> [u32; N] {
    let mut fixed = [0; N];
    for (slot, word) in fixed.iter_mut().zip(words) {
        *slot = *word;
    }
    fixed
}

/// `stages::read`, measured as `kind`.
fn read(kind: Kind, memory: &dyn GuestAccess, address: u64, count: u64) -> Result<Vec<u8>, Error> {
    measured::read(kind, address, count, || {
        stages::read(memory, address, count)
    })
}

/// One stream per vertex input the module declares, read as the fetch shader reads it.
pub(super) fn streams(
    vertex: &Stage,
    memory: &dyn GuestAccess,
) -> Result<Vec<VertexStream>, Error> {
    let mut streams = Vec::new();
    for input in &vertex.module.resources.vertex_inputs {
        let attribute = vertex
            .fetch
            .as_ref()
            .and_then(|fetch| fetch.attributes.get(usize::from(input.fetch_index)))
            .ok_or_else(|| Error::Request("a vertex input without a fetch entry".to_owned()))?;
        let table = WordPath::user_data(attribute.table_register).behind(attribute.table_dword);
        let words = words_at(&table, &vertex.user_data, memory, 4)?;
        let view = BufferView::from_words(fixed(&words));
        // The index register is the vertex index (v0) or an instance index.
        let per_instance = attribute.index_register != 0;
        let mut stream = VertexStream {
            location: u32::from(input.location),
            format: vk::Format::R32G32B32A32_SFLOAT,
            stride: view.stride,
            offset: u32::from(attribute.offset),
            per_instance,
            bytes: read(Kind::Streams, memory, view.address, view.bytes())?,
        };
        match attributes::integers(&view) {
            Some(integers) => {
                stream.bytes = integers.words(&stream.bytes, stream.stride, stream.offset);
                stream.stride = stream.stride.min(1) * attributes::WORDS_STRIDE;
                stream.offset = 0;
            }
            None => stream.format = formats::vertex(&view)?,
        }
        streams.push(stream);
    }
    Ok(streams)
}

/// The draw's index bytes, when it has an index buffer.
pub(super) fn indices(
    draw: &Draw,
    memory: &dyn GuestAccess,
) -> Result<Option<(Vec<u8>, vk::IndexType)>, Error> {
    let Indices::Buffer {
        address,
        wide,
        first,
    } = draw.indices
    else {
        return Ok(None);
    };
    let (size, kind) = match wide {
        true => (4, vk::IndexType::UINT32),
        false => (2, vk::IndexType::UINT16),
    };
    let start = address + u64::from(first) * size;
    let count = u64::from(draw.count) * size;
    let bytes = read(Kind::Indices, memory, start, count)?;
    Ok(Some((bytes, kind)))
}

/// The first vertex the fetch shader adds to every index, from its user-data register.
pub(super) fn vertex_offset(vertex: &Stage) -> Result<i32, Error> {
    let Some(fetch) = &vertex.fetch else {
        return Ok(0);
    };
    if let Some(register) = fetch.instance_offset_register {
        return Err(Error::Unsupported(format!(
            "a fetch shader with an instance offset in user SGPR s{register}"
        )));
    }
    let Some(register) = fetch.vertex_offset_register else {
        return Ok(0);
    };
    let word = vertex.user_data.get(usize::from(register)).copied();
    word.map(u32::cast_signed).ok_or_else(|| {
        Error::Request(format!(
            "the vertex offset in user SGPR s{register} is unset"
        ))
    })
}

/// The texture as a program that addresses it as `shape` reads it: the render target at its
/// address, or its bytes as guest memory holds them now (the device keeps what it made of
/// them and compares).
fn texture(
    texture: &Texture,
    shape: ImageShape,
    is_target: bool,
    memory: &dyn GuestAccess,
) -> Result<Bound, Error> {
    // A block-compressed texture is never a target: its memory was a target's before.
    let compressed = element(texture.data_format).is_some_and(|(_, block)| block > 1);
    if is_target && !compressed {
        if shape != ImageShape::Plane {
            let at = texture.address;
            return Err(Error::Unsupported(format!(
                "the render target at {at:#x} read as {shape:?}"
            )));
        }
        return Ok(Bound::Target(texture.address, *texture));
    }
    let (key, view) = textures::texture(texture, shape)?;
    let count = key.surface.layout()?.bytes;
    let bytes = read(Kind::Textures, memory, key.address, count)?;
    Ok(Bound::Texture(TextureSpec { key, view, bytes }))
}

/// The stage's descriptor set by binding, as its resource plan lays it out.
pub(super) fn bound(
    stage: &Stage,
    memory: &dyn GuestAccess,
    is_target: &dyn Fn(u64) -> bool,
) -> Result<Vec<(u32, Bound)>, Error> {
    let plan = &stage.module.resources;
    let words = |path: &WordPath, count: usize| words_at(path, &stage.user_data, memory, count);
    let mut bound = Vec::new();
    for buffer in &plan.buffers {
        let view = BufferView::from_words(fixed(&words(&buffer.location, 4)?));
        let mut bytes = read(Kind::Buffers, memory, view.address, view.bytes())?;
        // The program reads whole dwords, and a buffer needs at least one.
        bytes.resize(bytes.len().next_multiple_of(4).max(4), 0);
        bound.push((buffer.binding, Bound::Storage(bytes)));
    }
    for image in &plan.images {
        let count = if image.short_descriptor { 4 } else { 8 };
        let described = Texture::from_words(fixed(&words(&image.location, count)?));
        let is_target = is_target(described.address);
        let source = texture(&described, image.shape, is_target, memory)?;
        bound.push((image.binding, source));
    }
    for sampler in &plan.samplers {
        let described = Sampler::from_words(fixed(&words(&sampler.location, 4)?));
        let spec = samplers::sampler(&described)?;
        bound.push((sampler.binding, Bound::Sampler(spec)));
    }
    if let Some(binding) = plan.words_binding {
        let mut block = vec![0u8; plan.words.len() * 4];
        for planned in &plan.words {
            let word = words(&planned.location, 1)?;
            let at = planned.index as usize * 4;
            let slot = block.get_mut(at..at + 4);
            let (Some(slot), Some(word)) = (slot, word.first()) else {
                return Err(Error::Request("a draw word outside its block".to_owned()));
            };
            slot.copy_from_slice(&word.to_le_bytes());
        }
        bound.push((binding, Bound::Words(block)));
    }
    Ok(bound)
}
