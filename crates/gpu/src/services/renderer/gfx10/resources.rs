//! What a PS5 draw's programs read: buffers, textures, samplers and their draw words, and the
//! draw's indices. `fetch` has the vertex programs' formatted loads.
//!
//! **A texture is a render target's image only when it is exactly that target:** address,
//! size, format and swizzle mode. One that overlaps a target, or its HTILE, in any other way
//! is refused, and so is one at the same address. Any other is read from memory, if it is
//! linear: there is no gfx10 detiler.

#[path = "resource_built.rs"]
mod built;
#[path = "resource_tables.rs"]
mod tables;
#[path = "resource_textures.rs"]
mod texture;
pub(super) use texture::texture_keys::uncompressed;

use ash::vk;
use os::GuestAccess;
use shader::{BufferShape, FetchedBuffer, FetchedWord, ImageShape};

use super::fetch::{self, Indices};
use super::modules::{Module, Modules};
use super::{Draw, refuse};
use crate::constants::gfx10_draw::INDEX_TYPE;
use crate::model::Error;
use crate::model::gfx10::DrawSource;
use crate::model::gfx10::descriptors::sampler;
use crate::model::gfx10::surfaces::Rendered;
use crate::services::gfx10_times::{self, Part};
use crate::services::platform::TableImageIndex;
use crate::services::renderer::bindings::fixed;
use crate::services::renderer::bound::Lookup;
use crate::services::renderer::kept_tables::KeptTables;
use crate::services::renderer::read_plan::Cursor;
use crate::services::renderer::request::{Bound, SamplerSpec};
use crate::services::renderer::samplers;
use crate::services::renderer::stages::read;

/// The type's two bits, and bit 10, which the title sets. Both references read only the first
/// two (rps5e `render/mod.rs:194-200`, AnyPS5 `Execution/src/Pm4.cpp:158`).
const INDEX_TYPE_BITS: u32 = 0x403;

/// The kept tables as the device has them, and its tables' images.
pub(super) type Tables<'a> = (&'a KeptTables, &'a TableImageIndex);

/// What a draw can read: the targets drawn into, and the memory that isn't theirs. With them,
/// the modules kept for its programs, the device's kept textures and tables' images (looks
/// that change nothing there), and the kept tables as the device has them.
#[derive(Clone, Copy)]
pub(super) struct Guest<'a> {
    pub rendered: &'a Rendered,
    pub memory: &'a dyn GuestAccess,
    pub modules: &'a Modules,
    pub textures: Lookup<'a>,
    pub tables: &'a KeptTables,
    pub table_images: &'a TableImageIndex,
}

impl<'a> Guest<'a> {
    /// This, for a program with this user data.
    pub fn with(self, user_data: &'a [u32]) -> Sources<'a> {
        Sources {
            user_data,
            guest: self,
        }
    }
}

/// Where a program's resources come from.
#[derive(Clone, Copy)]
pub(super) struct Sources<'a> {
    user_data: &'a [u32],
    guest: Guest<'a>,
}

impl Sources<'_> {
    /// The bytes a program reads dwords from. A V# that swizzles, adds the lane, or isn't a
    /// buffer has no shape.
    fn buffer(&self, words: [u32; 4]) -> Result<Bound, Error> {
        let shape = BufferShape::of(words);
        let shape = shape.map_err(|error| Error::Shader(format!("a buffer: {error}")))?;
        let buffer = FetchedBuffer {
            shape,
            descriptor: words,
            offset: 0,
            scalar_offset: 0,
            index: None,
        };
        // Records of `stride` bytes, or bytes without one.
        let count = u64::from(buffer.stride().max(1)) * u64::from(buffer.records());
        let read_all = || read(self.guest.memory, buffer.address(), count);
        let mut bytes = gfx10_times::read(Part::BufferReads, count, read_all)?;
        bytes.resize(bytes.len().next_multiple_of(4).max(4), 0);
        Ok(Bound::Storage(bytes.into()))
    }

    fn texture(&self, words: [u32; 8], shape: ImageShape) -> Result<Bound, Error> {
        let (rendered, memory) = (self.guest.rendered, self.guest.memory);
        let bound = texture::bound(words, shape, rendered, memory, self.guest.textures)?;
        super::undrawn_levels::shown(bound, rendered, memory)
    }
}

fn sampler_bound(words: [u32; 4]) -> Result<Bound, Error> {
    Ok(Bound::Sampler(sampler_spec(words)?))
}

/// An S#'s sampler in the device's terms.
fn sampler_spec(words: [u32; 4]) -> Result<SamplerSpec, Error> {
    let described = sampler(words).map_err(Error::Unsupported)?;
    samplers::sampler(&described)
}

/// The stage's descriptor set, by binding number. `loads` are its formatted loads.
pub(super) fn bound(
    program: &Module,
    sources: Sources<'_>,
    loads: Option<(&[FetchedBuffer], &Indices)>,
) -> Result<Vec<(u32, Bound)>, Error> {
    sources
        .guest
        .modules
        .described(program, sources.user_data, sources.guest.memory, |words| {
            add(program, sources, loads, words)
        })
}

fn add(
    program: &Module,
    sources: Sources<'_>,
    loads: Option<(&[FetchedBuffer], &Indices)>,
    words: &mut Cursor<'_>,
) -> Result<Vec<(u32, Bound)>, Error> {
    let plan = &program.resources;
    let mut bound = Vec::new();
    for buffer in &plan.buffers {
        let described = fixed(words.next()?);
        bound.push((buffer.binding, sources.buffer(described)?));
    }
    for image in &plan.images {
        if image.short_descriptor {
            return refuse(format!("a texture of four words at {}", image.location));
        }
        let described = fixed(words.next()?);
        bound.push((image.binding, sources.texture(described, image.shape)?));
    }
    for planned in &plan.samplers {
        bound.push((planned.binding, sampler_bound(fixed(words.next()?))?));
    }
    // The draw words, then the words of each formatted load.
    let mut block = vec![0; plan.words.len() + plan.fetched.len() * FetchedWord::COUNT];
    for planned in &plan.words {
        let [word] = fixed(words.next()?);
        let slot = block.get_mut(planned.index as usize);
        *slot.ok_or_else(|| Error::Request("a draw word outside its block".to_owned()))? = word;
    }
    if !plan.fetched.is_empty() {
        let Some((loads, indices)) = loads else {
            return refuse("formatted loads outside a vertex program");
        };
        let memory = sources.guest.memory;
        bound.extend(fetch::bind(plan, loads, indices, &mut block, memory)?);
    }
    bound.extend(built::bound(program, plan, sources)?);
    if let Some(binding) = plan.words_binding {
        let bytes = block.iter().flat_map(|word| word.to_le_bytes()).collect();
        bound.push((binding, Bound::Words(bytes)));
    }
    Ok(bound)
}

/// The draw's index bytes, when it has indices.
pub(super) fn indices(
    draw: Draw<'_>,
    memory: &dyn GuestAccess,
) -> Result<Option<(Vec<u8>, vk::IndexType)>, Error> {
    let DrawSource::Indexed { first } = draw.source else {
        return Ok(None);
    };
    let register = draw.state.user_config(INDEX_TYPE);
    let (size, kind) = match (register & !INDEX_TYPE_BITS, register & 3) {
        (0, 0) => (2, vk::IndexType::UINT16),
        (0, 1) => (4, vk::IndexType::UINT32),
        _ => {
            return refuse(format!(
                "an index type: user-config register {INDEX_TYPE:#x} is {register:#x}"
            ));
        }
    };
    let start = draw.state.index_base + u64::from(first) * size;
    let length = u64::from(draw.count) * size;
    let read_all = || read(memory, start, length);
    let bytes = gfx10_times::read(Part::IndexReads, length, read_all)?;
    Ok(Some((bytes, kind)))
}
