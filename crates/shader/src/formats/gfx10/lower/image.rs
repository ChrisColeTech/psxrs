use super::{no_rule, operands, own_record, refuse};
use crate::constants::gfx10::{FIELD_ADDRESS, FIELD_DIMENSION, FIELD_IMAGE_FLAGS};
use crate::constants::gfx10_opcodes::mimg;
use crate::model::gfx10::{self, Dimension};
use crate::model::{Control, Error, ImageShape, Instruction, Operand, ShapedImage};

/// `image_sample_a` is `image_sample` whose S# may set word 3's reserved bits, which change
/// nothing (AnyPS5 `RdnaImageOpDecoder.cpp:68`, `ResourceTracker.cpp:307-314`; rps5e decodes
/// it as an alias, `decode.rs:1540`).
const SAMPLES: [u16; 2] = [mimg::IMAGE_SAMPLE, mimg::IMAGE_SAMPLE_A];
const READS: [u16; 3] = [mimg::IMAGE_LOAD, mimg::IMAGE_SAMPLE, mimg::IMAGE_SAMPLE_A];

/// The shape the instruction addresses. gfx7 takes it from the T#, which the translator also
/// checks here when the draw supplied it.
fn shape(instruction: &gfx10::Instruction, dimension: Dimension) -> Result<ImageShape, Error> {
    match dimension {
        Dimension::D2 => Ok(ImageShape::Plane),
        Dimension::D3 => Ok(ImageShape::Volume),
        other => Err(refuse(
            instruction,
            FIELD_DIMENSION,
            format!("{other:?} has no rule"),
        )),
    }
}

/// `image_sample`, `image_load` and `image_store`. The record's first two sources are the T#
/// and the S# (for a store, the T# and the first data register); the coordinates, in sequence
/// or in separate registers, are in its control.
pub(super) fn lower(instruction: &gfx10::Instruction) -> Result<Instruction, Error> {
    let gfx10::Control::Image(control) = instruction.control else {
        return Err(no_rule(instruction));
    };
    let store = instruction.opcode == mimg::IMAGE_STORE;
    if !READS.contains(&instruction.opcode) && !store {
        return Err(no_rule(instruction));
    }
    // A store's data registers come first (`formats/gfx10/image.rs`).
    let (data, sources) = match store {
        true => instruction
            .sources
            .split_first()
            .map(|(data, rest)| (Some(*data), rest)),
        false => Some((None, instruction.sources.as_slice())),
    }
    .ok_or_else(|| no_rule(instruction))?;
    if control.unnormalized && SAMPLES.contains(&instruction.opcode) {
        let reason = "unorm on a sample has no rule";
        return Err(refuse(instruction, FIELD_IMAGE_FLAGS, reason));
    }
    if control.globally_coherent || control.device_coherent || control.system_coherent {
        let reason = "glc, dlc and slc have no rule";
        return Err(refuse(instruction, FIELD_IMAGE_FLAGS, reason));
    }
    let shape = shape(instruction, control.dimension)?;
    let mut coordinates = [0; 3];
    let (addresses, descriptors) = sources
        .split_at_checked(usize::from(control.addresses))
        .ok_or_else(|| no_rule(instruction))?;
    let count = shape.coordinates();
    for (index, coordinate) in coordinates.iter_mut().enumerate().take(count) {
        // In sequence there is one operand, the first register.
        let (operand, step) = if control.non_sequential {
            (addresses.get(index), 0)
        } else {
            (addresses.first(), index as u8)
        };
        *coordinate = match operand.map(|operand| operands::source(*operand)) {
            Some(Operand::Vgpr(register)) => register.checked_add(step),
            _ => None,
        }
        .ok_or_else(|| {
            let reason = format!("coordinate {index} has no register");
            refuse(instruction, FIELD_ADDRESS, reason)
        })?;
    }
    let mut lowered = own_record(instruction)?;
    lowered.sources = [Operand::None; 4];
    for (slot, descriptor) in lowered.sources.iter_mut().zip(descriptors) {
        *slot = operands::source(*descriptor);
    }
    if let Some(data) = data {
        lowered.sources[1] = operands::source(data);
    }
    lowered.control = Control::ShapedImage(ShapedImage {
        shape,
        data_mask: control.data_mask,
        coordinates,
    });
    Ok(lowered)
}
