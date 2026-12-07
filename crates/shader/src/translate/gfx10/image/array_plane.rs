//! A texel load or store of the array shape over a T# of a plain 2D image addresses it as 2D:
//! the layer coordinate isn't there to pick another (rps5e `ps5gpu/src/shader/image.rs`
//! `texel_address_inside`: only a 1D or 3D T# limits where an array access reaches; a 2D one
//! takes it everywhere). GTA VI's `9705d097` stores `dim:SQ_RSRC_IMG_2D_ARRAY` through a type
//! 9 T#. The instruction becomes the 2D one, without its layer register. Samples and the
//! other forms keep their refusal.

use crate::constants::gfx10_opcodes::mimg;
use crate::constants::{IMAGE_DESCRIPTOR_DWORDS, IMAGE_TYPE_2D, IMAGE_TYPE_SHIFT};
use crate::model::{ImageShape, Instruction, ShapedImage};
use crate::translate::Translator;
use crate::translate::gfx10::operation;

/// The place of the layer among a 2D array's address registers.
const LAYER_ADDRESS: usize = 2;

impl Translator<'_> {
    pub(super) fn array_over_plane(
        &mut self,
        instruction: &Instruction,
        control: ShapedImage,
    ) -> ShapedImage {
        let Some(("mimg", number)) = operation(instruction) else {
            return control;
        };
        let texel = [
            mimg::IMAGE_LOAD,
            mimg::IMAGE_LOAD_MIP,
            mimg::IMAGE_STORE,
            mimg::IMAGE_STORE_MIP,
        ];
        let layered = control.shape == ImageShape::Layers && !control.cube;
        if !layered || control.halves_from.is_some() || !texel.contains(&number) {
            return control;
        }
        let operand = instruction.sources[0];
        let Ok(descriptor) = self.descriptor(instruction, operand, IMAGE_DESCRIPTOR_DWORDS) else {
            return control;
        };
        let registers = &self.binary.registers;
        let supplied = registers.words(&descriptor, IMAGE_DESCRIPTOR_DWORDS);
        let plain = supplied.filter(|_| !registers.assume_2d_images);
        if plain.is_none_or(|words| words[3] >> IMAGE_TYPE_SHIFT != IMAGE_TYPE_2D) {
            return control;
        }
        let mut addresses = control.addresses;
        addresses.copy_within(LAYER_ADDRESS + 1.., LAYER_ADDRESS);
        ShapedImage {
            shape: ImageShape::Plane,
            addresses,
            count: control.count - 1,
            ..control
        }
    }
}
