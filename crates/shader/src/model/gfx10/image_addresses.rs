//! How many address registers a gfx10 MIMG instruction reads. They come in a fixed order: the
//! packed texel offset, the bias, the compare reference, the derivatives, the coordinates (with
//! the layer or face, then the sample index), then the level. Each is there only when the
//! form has it (LLVM's `MIMGBaseOpcode` address list; rps5e `translate/memory.rs:1434-1470`
//! counts the same).
//!
//! **`a16`.** The coordinates and the level are 16 bits each, two to a register, low half
//! first; the offset, bias, reference and derivatives keep a register each (rps5e, same
//! lines: "A16 leaves them 32-bit"; `llvm-mc -mcpu=gfx1013` takes five registers for a 2D
//! `image_sample_d ... a16`, not three).

use super::Dimension;
use crate::constants::gfx10_opcodes::mimg;
use crate::model::image_form::{gather_form, sample_form, unadjusted};

/// The image atomics, `image_atomic_swap` to `image_atomic_dec`: addressed as a load is.
pub const ATOMICS: std::ops::RangeInclusive<u16> = mimg::IMAGE_ATOMIC_SWAP..=mimg::IMAGE_ATOMIC_DEC;

/// The registers before the 16-bit addresses and how many 16-bit addresses follow, of a
/// sample or gather with `a16`.
pub fn half_addresses(number: u16, dimension: Dimension) -> Option<(u8, u8)> {
    let number = unadjusted(number);
    let coordinates = dimension.coordinates();
    if let Some(form) = sample_form(number).or_else(|| gather_form(number)) {
        let before = form.before_coordinates(dimension.derivatives());
        return Some((before, coordinates + form.after_coordinates()));
    }
    match number {
        mimg::IMAGE_LOAD | mimg::IMAGE_STORE | mimg::IMAGE_GET_LOD => Some((0, coordinates)),
        number if ATOMICS.contains(&number) => Some((0, coordinates)),
        mimg::IMAGE_LOAD_MIP | mimg::IMAGE_STORE_MIP => Some((0, coordinates + 1)),
        _ => None,
    }
}

/// The address registers of opcode `number` (gfx10's MIMG number) for `dimension`, with
/// 16-bit addresses when `half`; `None` for an opcode this crate doesn't know the addresses
/// of.
pub fn image_addresses(number: u16, dimension: Dimension, half: bool) -> Option<u8> {
    if half {
        let (before, halves) = half_addresses(number, dimension)?;
        return Some(before + halves.div_ceil(2));
    }
    let number = unadjusted(number);
    let coordinates = dimension.coordinates();
    if let Some(form) = sample_form(number).or_else(|| gather_form(number)) {
        let before = form.before_coordinates(dimension.derivatives());
        return Some(before + coordinates + form.after_coordinates());
    }
    match number {
        mimg::IMAGE_LOAD | mimg::IMAGE_STORE | mimg::IMAGE_GET_LOD => Some(coordinates),
        number if ATOMICS.contains(&number) => Some(coordinates),
        mimg::IMAGE_LOAD_MIP | mimg::IMAGE_STORE_MIP => Some(coordinates + 1),
        // The level whose size is asked.
        mimg::IMAGE_GET_RESINFO => Some(1),
        _ => None,
    }
}
