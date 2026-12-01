//! The pad's buttons as the bits of `ScePadData`'s button word. reference-matched: shadPS4Plus
//! `pad/pad.h`, `OrbisPadButtonDataOffset`.

/// A button of the pad, as the bit the guest reads.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u32)]
pub enum PadButton {
    L3 = 0x2,
    R3 = 0x4,
    Options = 0x8,
    Up = 0x10,
    Right = 0x20,
    Down = 0x40,
    Left = 0x80,
    L2 = 0x100,
    R2 = 0x200,
    L1 = 0x400,
    R1 = 0x800,
    Triangle = 0x1000,
    Circle = 0x2000,
    Cross = 0x4000,
    Square = 0x8000,
    TouchPad = 0x10_0000,
}
