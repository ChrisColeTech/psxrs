//! The element format of a gfx7 untyped load (`buffer_load_format_*`), which comes from its
//! V#, so only the draw knows it. Sea Islands V# word 3: `DST_SEL_X..W` bits 0-11 (3 bits
//! each: 0 zero, 1 one, 4-7 x-w), `NUM_FORMAT` bits 12-14, `DATA_FORMAT` bits 15-18,
//! `ADD_TID_ENABLE` bit 23, `TYPE` bits 30-31 (0 is a buffer).

use super::buffer_shape::ChannelSelect;
use super::{Error, Generation};
use crate::constants::FIELD_FORMAT;

const SELECT_BITS: u32 = 3;
const SELECT_MASK: u32 = 0x7;
const SELECTS_MASK: u32 = 0xfff;
const NUMBER_SHIFT: u32 = 12;
const NUMBER_MASK: u32 = 0x7;
const DATA_SHIFT: u32 = 15;
const DATA_MASK: u32 = 0xf;
const ADD_LANE: u32 = 1 << 23;
const TYPE_SHIFT: u32 = 30;

/// The formats, and which channel gets which component, that a module is compiled for: a
/// part of its cache key. Only `of_gfx7` (or `PLANNING`) makes one.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct UntypedFormat {
    data_format: u8,
    number_format: u8,
    selects: u16,
}

impl UntypedFormat {
    /// A format to plan with, before any V# is known: four 32-bit floats, x y z w.
    pub const PLANNING: Self = Self {
        data_format: 14,
        number_format: 7,
        selects: 4 | 5 << 3 | 6 << 6 | 7 << 9,
    };

    /// The format of a V# by its word 3, or why no rule reads it.
    pub fn of_gfx7(word: u32) -> Result<Self, Error> {
        let refused = |reason: &str| {
            let detail = format!("V# word 3 {word:08x}: {reason}");
            Err(Error::decode(Generation::Gfx7, 0, FIELD_FORMAT, detail))
        };
        if word >> TYPE_SHIFT != 0 {
            return refused("its type is not a buffer's");
        }
        if word & ADD_LANE != 0 {
            return refused("adding the lane number to the index has no rule");
        }
        let selects = word & SELECTS_MASK;
        for channel in 0..4 {
            let select = selects >> (channel * SELECT_BITS) & SELECT_MASK;
            if select == 2 || select == 3 {
                return refused(&format!("component select {select} is reserved"));
            }
        }
        Ok(Self {
            data_format: (word >> DATA_SHIFT & DATA_MASK) as u8,
            number_format: (word >> NUMBER_SHIFT & NUMBER_MASK) as u8,
            selects: selects as u16,
        })
    }

    pub fn data_format(self) -> u8 {
        self.data_format
    }

    pub fn number_format(self) -> u8 {
        self.number_format
    }

    /// What register channel 0 to 3 gets.
    pub fn channel(self, channel: u8) -> ChannelSelect {
        let select = u32::from(self.selects) >> (u32::from(channel) * SELECT_BITS);
        match select & SELECT_MASK {
            0 => ChannelSelect::Zero,
            1 => ChannelSelect::One,
            component => ChannelSelect::Component(component as usize & 3),
        }
    }
}
