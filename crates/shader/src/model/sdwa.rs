use super::Control;
use super::gfx10::{SdwaSelect, SdwaUnused};

/// The part of a register an SDWA source reads, extended to a word with its sign or with zeros.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SdwaSource {
    pub select: SdwaSelect,
    pub sign: bool,
}

impl SdwaSource {
    /// The selected bits' shift and width; `None` for the whole word.
    pub fn field(self) -> Option<(u32, u32)> {
        field(self.select)
    }
}

/// The shift and width of a byte or a word of a register; `None` for the whole word.
pub fn field(select: SdwaSelect) -> Option<(u32, u32)> {
    match select {
        SdwaSelect::Byte(byte) => Some((8 * u32::from(byte), 8)),
        SdwaSelect::Word(word) => Some((16 * u32::from(word), 16)),
        SdwaSelect::Dword => None,
    }
}

/// gfx10 SDWA (sub-dword addressing): the operation reads a part of each source and writes its
/// result to a part of the destination. It runs with `long`'s modifiers: as
/// `Control::Modifiers` when set, else with none (`Control::None`).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Sdwa {
    pub sources: [SdwaSource; 2],
    pub destination: SdwaSelect,
    pub unused: SdwaUnused,
    pub long: bool,
    pub absolute: u8,
    pub negate: u8,
    pub clamp: bool,
    pub output: u8,
}

impl Sdwa {
    /// The control the operation itself runs with, on the selected parts.
    pub fn operation(&self) -> Control {
        if !self.long {
            return Control::None;
        }
        Control::Modifiers {
            absolute: self.absolute,
            negate: self.negate,
            clamp: self.clamp,
            output: self.output,
        }
    }
}
