//! The part of a gfx10 V# that a formatted load is compiled for.

use super::gfx10::BufferFormat;
use super::{Error, Generation};
use crate::constants::DWORD_BYTES;
use crate::constants::gfx10::{
    FIELD_BUFFER, V_ADD_LANE, V_FORMAT_MASK, V_FORMAT_SHIFT, V_RANGE_SHIFT, V_SELECT_BITS,
    V_SELECT_MASK, V_SELECTS_MASK, V_SWIZZLE, V_TWO_BITS, V_TYPE_SHIFT,
};

/// What register channel a load writes.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ChannelSelect {
    Zero,
    /// 1.0, or 1 in an integer format.
    One,
    Component(usize),
}

/// How a V# limits a load, by its `OOB_SELECT`. `offset` is the instruction's and `scalar`
/// the scalar offset; `bytes` is the whole element's, whatever the load returns of it.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum RangeCheck {
    /// 0: `index < records` and `offset + bytes <= stride`.
    Structured,
    /// 1: `index < records`.
    Index,
    /// 2: `records != 0`.
    NotEmpty,
    /// 3: `scalar + offset + bytes <= records`, whatever the index is.
    Raw,
}

/// The format, the component selects and the range check of a V#: what decides the module's
/// code, and so a part of its cache key. Only `of` makes one, so each can be translated.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct BufferShape {
    format: u8,
    selects: u16,
    range: RangeCheck,
}

fn refuse([low, high, records, control]: [u32; 4], reason: &str) -> Error {
    let words = format!("V# [{low:08x} {high:08x} {records:08x} {control:08x}]");
    Error::decode(
        Generation::Gfx10,
        0,
        FIELD_BUFFER,
        format!("{words}: {reason}"),
    )
}

impl BufferShape {
    /// A shape to plan with, before any V# is known: 32-bit floats.
    pub(crate) const PLANNING: Self = Self {
        format: 77,
        selects: 0xfac,
        range: RangeCheck::Structured,
    };

    /// How a V# limits an access, or why no rule addresses memory through it.
    fn range_of(descriptor: [u32; 4]) -> Result<RangeCheck, Error> {
        let [_, high, _, control] = descriptor;
        let refused = |reason: &str| Err(refuse(descriptor, reason));
        if control >> V_TYPE_SHIFT != 0 {
            return refused("its type is not a buffer's");
        }
        if high & V_SWIZZLE != 0 {
            return refused("swizzled addressing has no rule");
        }
        if control & V_ADD_LANE != 0 {
            return refused("adding the lane number to the index has no rule");
        }
        Ok(match control >> V_RANGE_SHIFT & V_TWO_BITS {
            0 => RangeCheck::Structured,
            1 => RangeCheck::Index,
            2 => RangeCheck::NotEmpty,
            _ => RangeCheck::Raw,
        })
    }

    /// The shape of a V# that dwords are read or written through. Its format and component
    /// selects don't count. Its address must be a whole dword's.
    pub fn of_dwords(descriptor: [u32; 4]) -> Result<Self, Error> {
        if !descriptor[0].is_multiple_of(DWORD_BYTES as u32) {
            let reason = "dwords through an address that is not a whole dword have no rule";
            return Err(refuse(descriptor, reason));
        }
        Ok(Self {
            range: Self::range_of(descriptor)?,
            ..Self::PLANNING
        })
    }

    /// The shape of a V#, or why no rule reads it.
    pub fn of(descriptor: [u32; 4]) -> Result<Self, Error> {
        let range = Self::range_of(descriptor)?;
        let control = descriptor[3];
        let refused = |reason: &str| Err(refuse(descriptor, reason));
        let format = control >> V_FORMAT_SHIFT & V_FORMAT_MASK;
        if BufferFormat::of(format).is_none() {
            return refused(&format!("format {format} has no rule"));
        }
        let selects = control & V_SELECTS_MASK;
        for channel in 0..4 {
            let select = selects >> (channel * V_SELECT_BITS) & V_SELECT_MASK;
            if select == 2 || select == 3 {
                return refused(&format!("component select {select} is reserved"));
            }
        }
        Ok(Self {
            format: format as u8,
            selects: selects as u16,
            range,
        })
    }

    pub fn format(self) -> Result<BufferFormat, Error> {
        let number = u32::from(self.format);
        BufferFormat::of(number).ok_or_else(|| Error::InvalidIr(format!("format {number}")))
    }

    pub fn range(self) -> RangeCheck {
        self.range
    }

    /// What register channel 0 to 3 gets. A component past the format's last one starts again
    /// at its first.
    pub fn channel(self, channel: u8, format: BufferFormat) -> ChannelSelect {
        let select = u32::from(self.selects) >> (u32::from(channel) * V_SELECT_BITS);
        match select & V_SELECT_MASK {
            0 => ChannelSelect::Zero,
            1 => ChannelSelect::One,
            component => ChannelSelect::Component((component as usize & 3) % format.widths.len()),
        }
    }
}
