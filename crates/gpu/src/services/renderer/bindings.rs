//! What a draw reads besides its registers: vertex streams by the fetch shader's table, the
//! index buffer, and each stage's buffers, textures, samplers and draw words by its resource
//! plan.

use ash::vk;
use os::GuestAccess;
use shader::{ImageShape, WordPath};

use super::formats;
use super::request::{Bound, TextureSpec, VertexStream};
use super::stages::{Stage, read, words_at};
use crate::model::descriptors::{BufferView, Sampler, Texture};
use crate::model::{Draw, Error, Indices};

fn fixed<const N: usize>(words: &[u32]) -> [u32; N] {
    let mut fixed = [0; N];
    for (slot, word) in fixed.iter_mut().zip(words) {
        *slot = *word;
    }
    fixed
}

/// One stream per vertex input the module declares, read as the fetch shader reads it.
pub(super) fn streams(
    vertex: &Stage,
    memory: &dyn GuestAccess,
) -> Result<Vec<VertexStream>, Error> {
    let mut streams = Vec::new();
    for input in &vertex.compiled.resources.vertex_inputs {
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
        streams.push(VertexStream {
            location: u32::from(input.location),
            format: formats::vertex(&view)?,
            stride: view.stride,
            offset: u32::from(attribute.offset),
            per_instance,
            bytes: read(memory, view.address, view.bytes())?,
        });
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
    let bytes = read(memory, start, u64::from(draw.count) * size)?;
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

fn texture(texture: &Texture, is_target: bool, memory: &dyn GuestAccess) -> Result<Bound, Error> {
    if is_target {
        return Ok(Bound::Target(texture.address, *texture));
    }
    let (format, channels) = formats::texture(texture)?;
    // Only level 0 is read; a program that asks for another level samples level 0.
    let pitch = texture.pitch.max(texture.width);
    let bytes = u64::from(pitch) * u64::from(texture.height) * 4;
    Ok(Bound::Texture(TextureSpec {
        width: texture.width,
        height: texture.height,
        pitch,
        format,
        channels,
        bytes: read(memory, texture.address, bytes)?,
    }))
}

/// The stage's descriptor set by binding, as its resource plan lays it out.
pub(super) fn bound(
    stage: &Stage,
    memory: &dyn GuestAccess,
    is_target: &dyn Fn(u64) -> bool,
) -> Result<Vec<(u32, Bound)>, Error> {
    let plan = &stage.compiled.resources;
    let words = |path: &WordPath, count: usize| words_at(path, &stage.user_data, memory, count);
    let mut bound = Vec::new();
    for buffer in &plan.buffers {
        let view = BufferView::from_words(fixed(&words(&buffer.location, 4)?));
        let mut bytes = read(memory, view.address, view.bytes())?;
        // The program reads whole dwords, and a buffer needs at least one.
        bytes.resize(bytes.len().next_multiple_of(4).max(4), 0);
        bound.push((buffer.binding, Bound::Storage(bytes)));
    }
    for image in &plan.images {
        if image.shape != ImageShape::Plane {
            let (shape, location) = (image.shape, &image.location);
            return Err(Error::Unsupported(format!(
                "a {shape:?} texture at {location}"
            )));
        }
        let count = if image.short_descriptor { 4 } else { 8 };
        let described = Texture::from_words(fixed(&words(&image.location, count)?));
        let is_target = is_target(described.address);
        bound.push((image.binding, texture(&described, is_target, memory)?));
    }
    for sampler in &plan.samplers {
        let described = Sampler::from_words(fixed(&words(&sampler.location, 4)?));
        let spec = formats::sampler(&described)?;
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
