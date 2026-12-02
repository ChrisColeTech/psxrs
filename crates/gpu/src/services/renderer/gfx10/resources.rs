//! What a PS5 draw's programs read: buffers, textures, samplers and their draw words, and the
//! draw's indices. `fetch` has the vertex programs' formatted loads.
//!
//! **A texture is a render target's image only when it is exactly that target:** address,
//! size, format and swizzle mode. One that overlaps a target, or its HTILE, in any other way
//! is refused, and so is one at the same address. Any other is read from memory, if it is
//! linear: there is no gfx10 detiler.

use ash::vk;
use os::GuestAccess;
use shader::{BufferShape, CompiledShader, FetchedBuffer, FetchedWord, ImageShape, WordPath};

use super::fetch::{self, Indices};
use super::modules::Modules;
use super::{Draw, refuse};
use crate::constants::gfx10_draw::INDEX_TYPE;
use crate::model::Error;
use crate::model::gfx10::DrawSource;
use crate::model::gfx10::descriptors::{Image, sampler};
use crate::model::gfx10::surfaces::Rendered;
use crate::services::gfx10_textures;
use crate::services::gfx10_times::{self, Part};
use crate::services::renderer::bound::Lookup;
use crate::services::renderer::pool::Pool;
use crate::services::renderer::request::{Bound, TextureSpec};
use crate::services::renderer::stages::{read, words_at};
use crate::services::renderer::texture_reads::texture_bytes;
use crate::services::renderer::{samplers, textures};

/// The type's two bits, and bit 10, which the title sets. Both references read only the first
/// two (rps5e `render/mod.rs:194-200`, AnyPS5 `Execution/src/Pm4.cpp:158`).
const INDEX_TYPE_BITS: u32 = 0x403;

/// What a draw can read: the targets drawn into, and the memory that isn't theirs. With them,
/// the modules kept for its programs, and the device's kept textures (a lookup that changes
/// nothing there).
#[derive(Clone, Copy)]
pub(super) struct Guest<'a> {
    pub rendered: &'a Rendered,
    pub memory: &'a dyn GuestAccess,
    pub modules: &'a Modules,
    pub textures: Lookup<'a>,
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
    fn words<const N: usize>(&self, path: &WordPath) -> Result<[u32; N], Error> {
        let words = words_at(path, self.user_data, self.guest.memory, N)?;
        let words = words.try_into();
        words.map_err(|_| Error::Request(format!("{path} has another number of words")))
    }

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
        Ok(Bound::Storage(bytes))
    }

    fn texture(&self, words: [u32; 8], shape: ImageShape) -> Result<Bound, Error> {
        let image = Image::from_words(words).map_err(Error::Unsupported)?;
        let at = image.texture.address;
        if shape != ImageShape::Plane {
            return refuse(format!("the texture at {at:#x} read as {shape:?}"));
        }
        match self.guest.rendered.at(at) {
            Some(target) if image.is(target) => Ok(Bound::Target(at, image.texture)),
            Some(target) => refuse(format!(
                "the render target at {at:#x}, {:?}, as a texture with the words {words:08x?}",
                target.layout
            )),
            None => self.in_memory(&image, shape),
        }
    }

    /// The texture's bytes as memory holds them now. Its whole range must be outside every
    /// target and its HTILE, which the checked memory refuses for every block it reads. As
    /// for the PS4's (`texture_reads`), **every byte is read and compared on every use** with
    /// those of the image the device keeps for it: when all match, the draw uses that image,
    /// and otherwise the bytes memory holds. So a change is seen by the next draw. A write
    /// **during** this read isn't: only the title can prevent that.
    fn in_memory(&self, image: &Image, shape: ImageShape) -> Result<Bound, Error> {
        let texture = image.in_memory().map_err(Error::Unsupported)?;
        let (key, view) = textures::texture(&texture, shape)?;
        let length = key.surface.layout()?.bytes;
        gfx10_textures::read(key.address, length);
        let kept = (self.guest.textures)(&key);
        let mut pool = Pool::default();
        let reading = (self.guest.memory, &mut pool);
        let compared = || texture_bytes(kept, reading, key.address, length);
        let bytes = gfx10_times::read(Part::TextureReads, length, compared)?;
        // No write-watch stamp: READS.md (g) checks PS4 textures first.
        Ok(Bound::Texture(TextureSpec {
            key,
            view,
            bytes,
            stamp: None,
        }))
    }
}

/// The stage's descriptor set, by binding number. `loads` are its formatted loads.
pub(super) fn bound(
    program: &CompiledShader,
    sources: Sources<'_>,
    loads: Option<(&[FetchedBuffer], &Indices)>,
) -> Result<Vec<(u32, Bound)>, Error> {
    let plan = &program.resources;
    let mut bound = Vec::new();
    for buffer in &plan.buffers {
        let words = sources.words(&buffer.location)?;
        bound.push((buffer.binding, sources.buffer(words)?));
    }
    for image in &plan.images {
        if image.short_descriptor {
            return refuse(format!("a texture of four words at {}", image.location));
        }
        let words = sources.words(&image.location)?;
        bound.push((image.binding, sources.texture(words, image.shape)?));
    }
    for planned in &plan.samplers {
        let words = sources.words(&planned.location)?;
        let described = sampler(words).map_err(Error::Unsupported)?;
        let spec = samplers::sampler(&described)?;
        bound.push((planned.binding, Bound::Sampler(spec)));
    }
    // The draw words, then the words of each formatted load.
    let mut block = vec![0; plan.words.len() + plan.fetched.len() * FetchedWord::COUNT];
    for planned in &plan.words {
        let [word] = sources.words(&planned.location)?;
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
