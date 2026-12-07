//! The MUBUF formatted rows: `buffer_load_format_*` and `buffer_store_format_*`, with the D16
//! forms (`formatted_half.rs`).

use crate::constants::gfx10_opcodes::mubuf as m;
use crate::model::{Error, Instruction};
use crate::translate::Translator;

/// A formatted load or store: whether it loads, its channels, and `Some(high)` for D16.
pub(super) type Row = (bool, u8, Option<bool>);

pub(super) fn format_row(number: u16) -> Option<Row> {
    Some(match number {
        m::BUFFER_LOAD_FORMAT_X => (true, 1, None),
        m::BUFFER_LOAD_FORMAT_XY => (true, 2, None),
        m::BUFFER_LOAD_FORMAT_XYZ => (true, 3, None),
        m::BUFFER_LOAD_FORMAT_XYZW => (true, 4, None),
        m::BUFFER_LOAD_FORMAT_D16_X => (true, 1, Some(false)),
        m::BUFFER_LOAD_FORMAT_D16_XY => (true, 2, Some(false)),
        m::BUFFER_LOAD_FORMAT_D16_XYZ => (true, 3, Some(false)),
        m::BUFFER_LOAD_FORMAT_D16_XYZW => (true, 4, Some(false)),
        m::BUFFER_LOAD_FORMAT_D16_HI_X => (true, 1, Some(true)),
        m::BUFFER_STORE_FORMAT_X => (false, 1, None),
        m::BUFFER_STORE_FORMAT_XY => (false, 2, None),
        m::BUFFER_STORE_FORMAT_XYZ => (false, 3, None),
        m::BUFFER_STORE_FORMAT_XYZW => (false, 4, None),
        m::BUFFER_STORE_FORMAT_D16_X => (false, 1, Some(false)),
        m::BUFFER_STORE_FORMAT_D16_XY => (false, 2, Some(false)),
        m::BUFFER_STORE_FORMAT_D16_XYZ => (false, 3, Some(false)),
        m::BUFFER_STORE_FORMAT_D16_XYZW => (false, 4, Some(false)),
        m::BUFFER_STORE_FORMAT_D16_HI_X => (false, 1, Some(true)),
        _ => return None,
    })
}

impl Translator<'_> {
    pub(super) fn format_row(
        &mut self,
        instruction: &Instruction,
        (load, channels, half): Row,
    ) -> Result<(), Error> {
        match load {
            true => self.load_format(instruction, channels, half),
            false => self.store_format(instruction, channels, half),
        }
    }
}
