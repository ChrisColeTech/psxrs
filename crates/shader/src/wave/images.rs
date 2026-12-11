//! The images a wave-model program reads (docs/waves/M7.md §14). An image instruction's T#
//! and S# are SGPRs, so wave-uniform; the dispatch binds the texture and the sampler they
//! describe the way a draw binds a stage's (`ResourcePlan`'s paths into the dispatch's data;
//! `image_paths.rs` finds them). The module checks at run time that the registers hold the
//! words that were bound (`wave_layout::FLAG_DESCRIPTOR`), so a path read wrongly is
//! reported, never sampled.

use super::facts::Facts;
use super::image_paths::Paths;
use crate::constants::opcodes::mimg;
use crate::constants::wave::{IMAGE_FIRST_BINDING, PARAM_IMAGE_SLOTS};
use crate::constants::{
    IMAGE_DESCRIPTOR_DWORDS, IMAGE_DESCRIPTOR_SHORT_DWORDS, SAMPLER_DESCRIPTOR_DWORDS,
};
use crate::model::image_form::{LevelSource, gather_form, sample_form};
use crate::model::{
    Class, Control, Error, Generation, ImageShape, Instruction, TexelNumber, WordPath,
};

/// What a wave-model image instruction does.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum ImageRead {
    /// `image_load` (level 0) and `image_load_mip` (the level after the coordinates): texels
    /// by integer coordinates.
    Load { level: bool },
    /// A sample at level 0 (`_lz`) or at the level after the coordinates (`_l`). A `_o` form
    /// adds a constant texel offset, held in the address register before the coordinates.
    Sample { level: bool, offset: bool },
    /// `image_gather4_lz` of one channel.
    Gather { channel: u8 },
    /// `image_store`: texels by integer coordinates, at the bound view's one level.
    Store,
}

/// One image binding of a wave-model module, and its sampler's.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WaveImage {
    /// The sampled image's binding; a sampler's is the next one.
    pub binding: u32,
    /// Where the T# is, and whether it is four words (`r128`) rather than eight.
    pub texture: WordPath,
    pub short: bool,
    /// The shape the program addresses: layers when the instruction says so (`da`), else a
    /// plane. The dispatch refuses a T# of another type by name.
    pub shape: ImageShape,
    /// Where the S# is, for a sample or a gather.
    pub sampler: Option<WordPath>,
    /// The binding is a storage image the module stores to.
    pub stored: bool,
    /// What its texels hold (`ShaderRegisters::texel_numbers` by binding; floats unless
    /// listed). The dispatch reads it from the T# and compiles again when it differs.
    pub number: TexelNumber,
}

impl WaveImage {
    pub fn sampler_binding(&self) -> u32 {
        self.binding + 1
    }

    /// The T#'s words the module checks.
    pub fn texture_words(&self) -> usize {
        match self.short {
            true => IMAGE_DESCRIPTOR_SHORT_DWORDS,
            false => IMAGE_DESCRIPTOR_DWORDS,
        }
    }
}

pub(super) struct ImagePlan {
    pub images: Vec<WaveImage>,
    /// Each instruction's image slot and read, for the image instructions.
    pub reads: Vec<Option<(usize, ImageRead)>>,
}

fn refused(instruction: &Instruction, reason: &str) -> Error {
    let text = format!(
        "{} at byte 0x{:x}: {reason}",
        instruction.mnemonic(),
        instruction.offset
    );
    Error::decode(Generation::Gfx7, instruction.offset, "wave model", text)
}

/// The read an image instruction makes, or its refusal by name.
fn read_of(instruction: &Instruction) -> Result<ImageRead, Error> {
    let Control::Image(control) = instruction.control else {
        return Err(refused(instruction, "has no image control"));
    };
    let opcode = instruction.opcode;
    if control.texture_fail {
        return Err(refused(instruction, "tfe has no rule in the wave model"));
    }
    match opcode {
        mimg::IMAGE_LOAD => return Ok(ImageRead::Load { level: false }),
        mimg::IMAGE_LOAD_MIP => return Ok(ImageRead::Load { level: true }),
        mimg::IMAGE_STORE => return Ok(ImageRead::Store),
        _ => {}
    }
    let level = |level: LevelSource| match level {
        LevelSource::Zero => Some(false),
        LevelSource::Lod => Some(true),
        _ => None,
    };
    let plain = |compare: bool, offset: bool, clamp: bool| !compare && !offset && !clamp;
    if control.unnormalized && (sample_form(opcode).or(gather_form(opcode))).is_some() {
        return Err(refused(instruction, "unorm on a sample has no rule"));
    }
    if let Some(form) = sample_form(opcode) {
        // `_o` adds a constant texel offset before the coordinates (`_lz`/`_l` forms only).
        return match level(form.level) {
            Some(level) if !form.compare && !form.clamp => Ok(ImageRead::Sample {
                level,
                offset: form.offset,
            }),
            _ => Err(refused(
                instruction,
                "a sample with derivatives, a bias, a compare or a clamp has no rule in the \
                 wave model",
            )),
        };
    }
    if let Some(form) = gather_form(opcode) {
        let one = control.data_mask.count_ones() == 1;
        if form.level == LevelSource::Zero && plain(form.compare, form.offset, form.clamp) && one {
            let channel = control.data_mask.trailing_zeros() as u8;
            return Ok(ImageRead::Gather { channel });
        }
        return Err(refused(
            instruction,
            "this gather has no rule in the wave model",
        ));
    }
    Err(refused(instruction, "has no rule in the wave model"))
}

impl ImagePlan {
    pub fn of(instructions: &[Instruction], facts: &Facts, user_sgprs: u32) -> Result<Self, Error> {
        let paths = Paths::of(instructions, facts, user_sgprs);
        let mut plan = ImagePlan {
            images: Vec::new(),
            reads: Vec::with_capacity(instructions.len()),
        };
        for (at, instruction) in instructions.iter().enumerate() {
            let read = match instruction.class {
                Class::Mimg => Some(plan.slot(instruction, (&paths, at))?),
                _ => None,
            };
            plan.reads.push(read);
        }
        Ok(plan)
    }

    fn slot(
        &mut self,
        instruction: &Instruction,
        (paths, at): (&Paths<'_>, usize),
    ) -> Result<(usize, ImageRead), Error> {
        let read = read_of(instruction)?;
        let Control::Image(control) = instruction.control else {
            return Err(refused(instruction, "has no image control"));
        };
        let unnamed = "its T# or S# isn't a run of the dispatch's words that the wave model can \
                       name (user data, or loaded at a constant offset behind it)";
        let mut wanted = WaveImage {
            binding: 0,
            texture: WordPath::user_data(0),
            short: control.short_descriptor,
            shape: match control.declare_array {
                true => ImageShape::Layers,
                false => ImageShape::Plane,
            },
            sampler: None,
            stored: read == ImageRead::Store,
            number: TexelNumber::Float,
        };
        let texture = paths.descriptor(instruction.sources[1], wanted.texture_words(), at);
        wanted.texture = texture.ok_or_else(|| refused(instruction, unnamed))?;
        if !matches!(read, ImageRead::Load { .. } | ImageRead::Store) {
            let sampler = paths.descriptor(instruction.sources[2], SAMPLER_DESCRIPTOR_DWORDS, at);
            wanted.sampler = Some(sampler.ok_or_else(|| refused(instruction, unnamed))?);
        }
        let same = |it: &WaveImage| {
            WaveImage {
                binding: 0,
                ..it.clone()
            } == wanted
        };
        if let Some(slot) = self.images.iter().position(same) {
            return Ok((slot, read));
        }
        let slot = self.images.len();
        if slot as u32 >= PARAM_IMAGE_SLOTS {
            let text = format!("a program with more than {PARAM_IMAGE_SLOTS} image bindings");
            return Err(refused(instruction, &text));
        }
        wanted.binding = IMAGE_FIRST_BINDING + 2 * slot as u32;
        self.images.push(wanted);
        Ok((slot, read))
    }
}
