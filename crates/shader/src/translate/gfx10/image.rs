//! gfx10 MIMG: the shape is in the instruction, and each address register is listed
//! (`formats/gfx10/lower/image.rs`). The forms are gfx7's, so their address order and sample
//! rules are `translate/image_address.rs`'s.

mod array_plane;
mod phi_leaves;
mod phi_sample;
mod sampler_word;
mod table_image;

use super::operation;
use crate::constants::HALF_BITS;
use crate::constants::gfx10::{FIELD_DIMENSION, FIELD_IMAGE_FLAGS};
use crate::constants::gfx10_opcodes::mimg;
use crate::constants::{
    IMAGE_DESCRIPTOR_DWORDS, IMAGE_TYPE_2D, IMAGE_TYPE_2D_ARRAY, IMAGE_TYPE_3D, IMAGE_TYPE_CUBE,
    IMAGE_TYPE_SHIFT,
};
use crate::model::{Error, ImageShape, Instruction, ShapedImage, ValueId, ValueKind, ValueType};
use crate::translate::Translator;
use crate::translate::image_address::Cursor;

/// T# types 8 (1D) and 12 (1D array).
const IMAGE_TYPE_1D: u32 = 8;
const IMAGE_TYPE_1D_ARRAY: u32 = 12;
const HALF_MASK: u32 = 0xffff;

impl Translator<'_> {
    /// The instruction says which shape it addresses. A T# the draw supplied must agree: what
    /// the hardware reads from one that does not was not checked.
    fn check_shape(
        &self,
        instruction: &Instruction,
        location: &crate::model::WordPath,
        control: &ShapedImage,
    ) -> Result<(), Error> {
        let registers = &self.binary.registers;
        let supplied = registers.words(location, IMAGE_DESCRIPTOR_DWORDS);
        let Some(words) = supplied.filter(|_| !registers.assume_2d_images) else {
            return Ok(());
        };
        let found = words[3] >> IMAGE_TYPE_SHIFT;
        let expected = match control.shape {
            ImageShape::Line => IMAGE_TYPE_1D,
            ImageShape::LineLayers => IMAGE_TYPE_1D_ARRAY,
            ImageShape::Plane => IMAGE_TYPE_2D,
            ImageShape::Volume => IMAGE_TYPE_3D,
            ImageShape::Layers if control.cube => IMAGE_TYPE_CUBE,
            ImageShape::Layers => IMAGE_TYPE_2D_ARRAY,
        };
        if found == expected {
            return Ok(());
        }
        let reason = format!("the T# at {location} has type {found}, not {expected}");
        Err(self.error(instruction, FIELD_DIMENSION, reason))
    }

    /// The image the instruction addresses: its first source is the T#, in draw-call words or
    /// in words the draw works out (`built`).
    fn shaped_resource(
        &mut self,
        instruction: &Instruction,
        control: &ShapedImage,
    ) -> Result<ValueId, Error> {
        let operand = instruction.sources[0];
        let kind = match self.descriptor(instruction, operand, IMAGE_DESCRIPTOR_DWORDS) {
            Ok(descriptor) => {
                self.check_shape(instruction, &descriptor, control)?;
                ValueKind::Image {
                    descriptor,
                    short_descriptor: false,
                    shape: control.shape,
                }
            }
            Err(refused) => match self.built(instruction, operand, refused) {
                Ok(descriptor) => ValueKind::BuiltImage {
                    descriptor,
                    shape: control.shape,
                },
                // A T# each lane picks from a bindless table (`image/table_image.rs`).
                Err(error) => {
                    (self.table_image(instruction, operand, control.shape)?).ok_or(error)?
                }
            },
        };
        self.resource(ValueType::Image, kind)
    }

    /// Every gfx10 image instruction with a row.
    pub(super) fn shaped_image(
        &mut self,
        instruction: &Instruction,
        control: ShapedImage,
    ) -> Result<(), Error> {
        let Some(("mimg", number)) = operation(instruction) else {
            return Err(self.untranslated(instruction));
        };
        let memory = matches!(
            number,
            mimg::IMAGE_STORE
                | mimg::IMAGE_STORE_MIP
                | mimg::IMAGE_LOAD
                | mimg::IMAGE_LOAD_MIP
                | mimg::IMAGE_GET_RESINFO
        ) || crate::model::gfx10::ATOMICS.contains(&number);
        // A T# or S# a lane's path chose: a sample for each leaf (`image/phi_leaves.rs`).
        if !memory && let Some(leaves) = self.phi_leaves(instruction)? {
            return self.phi_sample(instruction, control, leaves);
        }
        let control = self.array_over_plane(instruction, control);
        let image = self.shaped_resource(instruction, &control)?;
        match number {
            mimg::IMAGE_STORE | mimg::IMAGE_STORE_MIP => {
                let level = number == mimg::IMAGE_STORE_MIP;
                self.store_texel(instruction, control, image, level)
            }
            mimg::IMAGE_LOAD | mimg::IMAGE_LOAD_MIP => {
                let level = number == mimg::IMAGE_LOAD_MIP;
                self.load_texel(instruction, control, image, level)
            }
            mimg::IMAGE_GET_RESINFO => self.image_size(instruction, control, image),
            number if crate::model::gfx10::ATOMICS.contains(&number) => {
                self.atomic_texel(instruction, control, image, number)
            }
            number => self.sample_image(instruction, control, image, number),
        }
    }

    /// The registers a load writes: the enabled channels in order, or with `d16` two to a
    /// register, low half first. An odd count would leave half a register whose contents
    /// were not established.
    pub(super) fn write_results(
        &mut self,
        instruction: &Instruction,
        control: &ShapedImage,
        values: &[ValueId],
    ) -> Result<(), Error> {
        let crate::model::Operand::Vgpr(first) = instruction.destination else {
            return Err(self.untranslated(instruction));
        };
        if !control.half_data {
            for (register, value) in (first..).zip(values) {
                self.write(instruction, crate::model::Operand::Vgpr(register), *value)?;
            }
            return Ok(());
        }
        if !values.len().is_multiple_of(2) {
            let reason = format!("d16 with {} channels has no rule", values.len());
            return Err(self.error(instruction, FIELD_IMAGE_FLAGS, reason));
        }
        for (register, pair) in (first..).zip(values.chunks(2)) {
            let word = self.pack_halves(pair[0], pair[1])?;
            self.write(instruction, crate::model::Operand::Vgpr(register), word)?;
        }
        Ok(())
    }

    /// The instruction's addresses. With `a16` the registers from `halves_from` on hold two
    /// each, low half first: a 16-bit float each for a sample (`float`), a 16-bit integer for
    /// a texel's coordinates.
    pub(super) fn addresses<'a>(
        &mut self,
        instruction: &Instruction,
        control: &'a ShapedImage,
        float: bool,
    ) -> Result<Cursor<'a>, Error> {
        use crate::model::{BinaryOp, Operand, UnaryOp};
        let Some(from) = control.halves_from else {
            return Ok(Cursor::list(control.addresses()));
        };
        let mut values = Vec::new();
        for (index, register) in (0u8..).zip(control.addresses()) {
            let word = self.read(instruction, Operand::Vgpr(*register))?;
            if index < from {
                values.push(word);
                continue;
            }
            let high = self.with(BinaryOp::ShiftRightLogical, word, HALF_BITS)?;
            for half in [word, high] {
                values.push(match float {
                    true => self.unary(UnaryOp::HalfToFloat, half)?,
                    false => self.with(BinaryOp::And, half, HALF_MASK)?,
                });
            }
        }
        Ok(Cursor::read(values))
    }

    /// Two floats as 16-bit floats in one word, the first in the low half, each rounded to
    /// nearest even (which rounding the texture unit uses for `d16` was not measured).
    fn pack_halves(&mut self, low: ValueId, high: ValueId) -> Result<ValueId, Error> {
        use crate::model::{BinaryOp, UnaryOp};
        let low = self.unary(UnaryOp::FloatToHalf, low)?;
        let high = self.unary(UnaryOp::FloatToHalf, high)?;
        let high = self.with(BinaryOp::ShiftLeft, high, HALF_BITS)?;
        self.binary(BinaryOp::Or, low, high)
    }
}
