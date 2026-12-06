use super::{no_rule, operands, own_record, refuse};
use crate::constants::gfx10::{FIELD_ADDRESS, FIELD_DIMENSION, FIELD_IMAGE_FLAGS, IMAGE_ADDRESSES};
use crate::constants::gfx10_opcodes::mimg;
use crate::model::gfx10::{self, ATOMICS, Dimension, half_addresses};
use crate::model::image_form::{gather_form, sample_form, unadjusted};
use crate::model::{Control, Error, ImageShape, Instruction, Operand, ShapedImage};

/// The opcodes with a rule besides the samples and gathers (with gfx10's `_a` samples,
/// `model::image_form::unadjusted`).
const OTHERS: [u16; 6] = [
    mimg::IMAGE_LOAD,
    mimg::IMAGE_LOAD_MIP,
    mimg::IMAGE_STORE,
    mimg::IMAGE_STORE_MIP,
    mimg::IMAGE_GET_RESINFO,
    mimg::IMAGE_GET_LOD,
];
const STORES: [u16; 2] = [mimg::IMAGE_STORE, mimg::IMAGE_STORE_MIP];

/// The shape the instruction addresses. gfx7 takes it from the T#, which the translator also
/// checks here when the draw supplied it. A cube is addressed as its six faces (a layer each),
/// as on gfx7; multisampled images have no rule.
fn shape(instruction: &gfx10::Instruction, dimension: Dimension) -> Result<ImageShape, Error> {
    match dimension {
        Dimension::D1 => Ok(ImageShape::Line),
        Dimension::D1Array => Ok(ImageShape::LineLayers),
        Dimension::D2 => Ok(ImageShape::Plane),
        Dimension::D2Array | Dimension::Cube => Ok(ImageShape::Layers),
        Dimension::D3 => Ok(ImageShape::Volume),
        other => Err(refuse(
            instruction,
            FIELD_DIMENSION,
            format!("{other:?} has no rule"),
        )),
    }
}

/// An image atomic with a rule: one 32-bit word and an outcome no order of threads changes:
/// swap, compare-swap, increment and decrement are refused by name. `glc` returns the texel
/// it found, that of one order of the atomics, as on the console (the lead, 2026-12-05).
fn check_atomic(
    instruction: &gfx10::Instruction,
    control: &gfx10::ImageControl,
) -> Result<(), Error> {
    let ordered = [
        mimg::IMAGE_ATOMIC_SWAP,
        mimg::IMAGE_ATOMIC_CMPSWAP,
        mimg::IMAGE_ATOMIC_INC,
        mimg::IMAGE_ATOMIC_DEC,
    ];
    let reason = if ordered.contains(&instruction.opcode) {
        "its outcome depends on the order threads run it in: no rule"
    } else if control.data_mask != 1 {
        "a 64-bit atomic has no rule"
    } else {
        return Ok(());
    };
    Err(refuse(instruction, FIELD_IMAGE_FLAGS, reason))
}

/// Whether the opcode samples through an S#: its address is in normalized coordinates.
fn samples(opcode: u16) -> bool {
    let opcode = unadjusted(opcode);
    let sample = sample_form(opcode)
        .or_else(|| gather_form(opcode))
        .is_some();
    sample || opcode == mimg::IMAGE_GET_LOD
}

/// Every image opcode with a row. The record's first two sources are the T# and the S# (for
/// a store, the T# and the first data register); the address registers are in its control.
///
/// **Cache bits.** `glc`, `slc` and `dlc` choose how the caches keep the data. A dispatch's
/// check shows that no thread reads a texel another thread of it stores, and the device
/// orders separate work with barriers, so they change nothing the module can see.
pub(super) fn lower(instruction: &gfx10::Instruction) -> Result<Instruction, Error> {
    let gfx10::Control::Image(control) = instruction.control else {
        return Err(no_rule(instruction));
    };
    let opcode = instruction.opcode;
    let atomic = ATOMICS.contains(&opcode);
    let known = samples(opcode) || OTHERS.contains(&opcode) || atomic;
    if !known {
        return Err(no_rule(instruction));
    }
    if atomic {
        check_atomic(instruction, &control)?;
    }
    // A store's or an atomic's data registers come first (`formats/gfx10/image.rs`).
    let (data, sources) = match STORES.contains(&opcode) || atomic {
        true => instruction
            .sources
            .split_first()
            .map(|(data, rest)| (Some(*data), rest)),
        false => Some((None, instruction.sources.as_slice())),
    }
    .ok_or_else(|| no_rule(instruction))?;
    if control.unnormalized && samples(opcode) {
        let reason = "unorm on a sample has no rule";
        return Err(refuse(instruction, FIELD_IMAGE_FLAGS, reason));
    }
    let shape = shape(instruction, control.dimension)?;
    let (operands, descriptors) = sources
        .split_at_checked(usize::from(control.addresses))
        .ok_or_else(|| no_rule(instruction))?;
    let count = usize::from(control.address_count);
    let mut addresses = [0; IMAGE_ADDRESSES];
    for (index, address) in addresses.iter_mut().enumerate().take(count) {
        // In sequence there is one operand, the first register.
        let (operand, step) = match control.non_sequential {
            true => (operands.get(index), 0),
            false => (operands.first(), index as u8),
        };
        *address = match operand.map(|operand| operands::source(*operand)) {
            Some(Operand::Vgpr(register)) => register.checked_add(step),
            _ => None,
        }
        .ok_or_else(|| {
            let reason = format!("address {index} has no register");
            refuse(instruction, FIELD_ADDRESS, reason)
        })?;
    }
    let halves_from = match control.half_addresses {
        true => match half_addresses(opcode, control.dimension) {
            Some((before, _)) => Some(before),
            None => return Err(no_rule(instruction)),
        },
        false => None,
    };
    let mut lowered = own_record(instruction)?;
    lowered.sources = [Operand::None; 4];
    for (slot, descriptor) in lowered.sources.iter_mut().zip(descriptors) {
        *slot = operands::source(*descriptor);
    }
    if let Some(data) = data {
        lowered.sources[1] = operands::source(data);
        // An atomic with `glc` writes what it found to its data register.
        if atomic && control.globally_coherent {
            lowered.destination = operands::source(data);
        }
    }
    lowered.control = Control::ShapedImage(ShapedImage {
        shape,
        data_mask: control.data_mask,
        addresses,
        count: control.address_count,
        half_data: control.half_data,
        halves_from,
        cube: control.dimension == Dimension::Cube,
    });
    Ok(lowered)
}
