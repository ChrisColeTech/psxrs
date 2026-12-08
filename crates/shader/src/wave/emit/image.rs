//! MIMG in the wave model (`wave/images.rs`): each lane reads or writes the image the wave's
//! T# names at its own coordinates, and an inactive lane's result is dropped and its store not
//! made. The T# and S# are the wave's SGPRs; the dispatch bound the texture and the sampler
//! they describe (`image_bind.rs`), and the module reports a T# or S# that isn't the one bound
//! before using it.
//!
//! - `image_load`/`image_load_mip`: a fetch at integer coordinates, at level 0 or the level
//!   after them (counted from the T#'s base level, which the bound view starts at).
//! - `image_sample_lz`/`image_sample_l`: a sample at level 0 or the level after the
//!   coordinates, float coordinates (a layer is the third).
//! - `image_gather4_lz`: the data mask's one channel of the four texels, into four registers,
//!   as the draw path gathers (`translate/image_forms.rs`).
//! - `image_store`: the data mask's channels from consecutive registers, the others 0
//!   (reference-matched: shadPS4 `frontend/translate/vector_memory.cpp:499-506`).

use rspirv::dr::Operand as Spv;
use rspirv::spirv::{ImageOperands, Word};

use super::Emitter;
use super::core::spirv_error;
use crate::model::{Control, Error, Operand};
use crate::wave::images::ImageRead;

impl Emitter<'_> {
    /// `count` address registers from `first`, as a vector (one: the word).
    fn address_vector(&mut self, first: u8, count: u8, float: bool) -> Result<Word, Error> {
        let mut words = Vec::with_capacity(usize::from(count));
        for index in 0..count {
            let word = self.read(Operand::Vgpr(first.wrapping_add(index)))?;
            words.push(if float { self.float_of(word)? } else { word });
        }
        let component = if float { self.ty.f32 } else { self.ty.u32 };
        let ty = self.b.type_vector(component, u32::from(count));
        (self.b.composite_construct(ty, None, words)).map_err(spirv_error)
    }

    pub(super) fn image(&mut self) -> Result<(), Error> {
        let instruction = self.instruction();
        let (Some(Some((slot, read))), Control::Image(control), Operand::Vgpr(address)) = (
            self.images.reads.get(self.at).copied(),
            instruction.control,
            instruction.sources[0],
        ) else {
            return Err(self.refusal("has no rule in the wave model"));
        };
        self.check_descriptors(slot)?;
        let vars = self.image_vars[slot];
        let count = self.images.images[slot].shape.coordinates() as u8;
        let vec4 = self.b.type_vector(self.ty.f32, 4);
        let image = self.b.load(vars.image_type, None, vars.image, None, []);
        let image = image.map_err(spirv_error)?;
        let level = address.wrapping_add(count);
        let texel = match read {
            ImageRead::Store => {
                return self.store_texel(image, (address, count), control.data_mask);
            }
            ImageRead::Load { level: from } => {
                let coordinates = self.address_vector(address, count, false)?;
                let lod = match from {
                    true => self.read(Operand::Vgpr(level))?,
                    false => self.u(0),
                };
                let (operands, lod_only) = ([Spv::IdRef(lod)], Some(ImageOperands::LOD));
                let b = &mut self.b;
                b.image_fetch(vec4, None, image, coordinates, lod_only, operands)
            }
            _ => {
                let Some(sampler) = vars.sampler else {
                    return Err(self.refusal("a sample with no sampler bound"));
                };
                let coordinates = self.address_vector(address, count, true)?;
                let sampler_type = self.b.type_sampler();
                let sampler = self.b.load(sampler_type, None, sampler, None, []);
                let sampler = sampler.map_err(spirv_error)?;
                let ty = self.b.type_sampled_image(vars.image_type);
                let sampled = self.b.sampled_image(ty, None, image, sampler);
                let sampled = sampled.map_err(spirv_error)?;
                if let ImageRead::Gather { channel } = read {
                    let channel = self.u(u32::from(channel));
                    let b = &mut self.b;
                    b.image_gather(vec4, None, sampled, coordinates, channel, None, [])
                } else {
                    let lod = match read {
                        ImageRead::Sample { level: true } => {
                            let word = self.read(Operand::Vgpr(level))?;
                            self.float_of(word)?
                        }
                        _ => self.fl(0.0),
                    };
                    let (operands, b) = ([Spv::IdRef(lod)], &mut self.b);
                    let lod_only = ImageOperands::LOD;
                    b.image_sample_explicit_lod(
                        vec4,
                        None,
                        sampled,
                        coordinates,
                        lod_only,
                        operands,
                    )
                }
            }
        };
        let texel = texel.map_err(spirv_error)?;
        let mask = match read {
            ImageRead::Gather { .. } => 0b1111,
            _ => control.data_mask,
        };
        self.write_texel(texel, mask)
    }

    /// The enabled channels into consecutive registers from the data register, in active
    /// lanes.
    fn write_texel(&mut self, texel: Word, mask: u8) -> Result<(), Error> {
        let Operand::Vgpr(mut register) = self.instruction().destination else {
            return Err(self.refusal("writes no VGPR"));
        };
        let active = self.active()?;
        for channel in (0..4).filter(|it| mask >> it & 1 != 0) {
            let f32 = self.ty.f32;
            let value = self.b.composite_extract(f32, None, texel, [channel]);
            let word = self.word_of(value.map_err(spirv_error)?)?;
            self.write_lane(Operand::Vgpr(register), word, active)?;
            register = register.wrapping_add(1);
        }
        Ok(())
    }

    /// Writes the data registers' enabled channels (the others 0) at the lane's integer
    /// coordinates, in active lanes.
    fn store_texel(
        &mut self,
        image: Word,
        (address, count): (u8, u8),
        mask: u8,
    ) -> Result<(), Error> {
        let Operand::Vgpr(mut register) = self.instruction().destination else {
            return Err(self.refusal("stores no VGPR"));
        };
        let coordinates = self.address_vector(address, count, false)?;
        let zero = self.fl(0.0);
        let mut channels = [zero; 4];
        for (channel, slot) in channels.iter_mut().enumerate() {
            if mask >> channel & 1 != 0 {
                let word = self.read(Operand::Vgpr(register))?;
                *slot = self.float_of(word)?;
                register = register.wrapping_add(1);
            }
        }
        let vec4 = self.b.type_vector(self.ty.f32, 4);
        let texel = (self.b.composite_construct(vec4, None, channels)).map_err(spirv_error)?;
        let active = self.active()?;
        self.when(active, |emitter| {
            let b = &mut emitter.b;
            (b.image_write(image, coordinates, texel, None, [])).map_err(spirv_error)
        })
    }
}
