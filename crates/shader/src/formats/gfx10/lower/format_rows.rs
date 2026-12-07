//! The MUBUF formatted loads and stores, the D16 forms among them: the translator reads the
//! format from the V# (`translate/gfx10/formatted.rs`, `formatted_store.rs`).

use crate::constants::gfx10_opcodes::mubuf as own;

pub(super) const STORES: [u16; 9] = [
    own::BUFFER_STORE_FORMAT_X,
    own::BUFFER_STORE_FORMAT_XY,
    own::BUFFER_STORE_FORMAT_XYZ,
    own::BUFFER_STORE_FORMAT_XYZW,
    own::BUFFER_STORE_FORMAT_D16_X,
    own::BUFFER_STORE_FORMAT_D16_XY,
    own::BUFFER_STORE_FORMAT_D16_XYZ,
    own::BUFFER_STORE_FORMAT_D16_XYZW,
    own::BUFFER_STORE_FORMAT_D16_HI_X,
];

pub(super) const LOADS: [u16; 9] = [
    own::BUFFER_LOAD_FORMAT_X,
    own::BUFFER_LOAD_FORMAT_XY,
    own::BUFFER_LOAD_FORMAT_XYZ,
    own::BUFFER_LOAD_FORMAT_XYZW,
    own::BUFFER_LOAD_FORMAT_D16_X,
    own::BUFFER_LOAD_FORMAT_D16_XY,
    own::BUFFER_LOAD_FORMAT_D16_XYZ,
    own::BUFFER_LOAD_FORMAT_D16_XYZW,
    own::BUFFER_LOAD_FORMAT_D16_HI_X,
];
