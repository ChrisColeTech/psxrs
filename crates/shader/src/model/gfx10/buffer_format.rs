//! The unified format numbers of gfx10 buffers (docs/waves/RDNA.md, "The formats").

/// What a component's bits mean, in the order gfx10 numbers each layout's formats.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NumberFormat {
    Unorm,
    Snorm,
    Uscaled,
    Sscaled,
    Uint,
    Sint,
    Float,
}

use NumberFormat::{Float, Sint, Snorm, Sscaled, Uint, Unorm, Uscaled};

impl NumberFormat {
    pub(crate) fn is_signed(self) -> bool {
        matches!(self, Snorm | Sscaled | Sint)
    }

    /// Whether the register gets an integer and not a float.
    pub fn is_integer(self) -> bool {
        matches!(self, Uint | Sint)
    }
}

/// How an element is stored: the width in bits of each component, from the lowest bit of the
/// first byte up with no gaps. None of them crosses a dword of the element.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct BufferFormat {
    pub widths: &'static [u8],
    pub number: NumberFormat,
}

const SMALL: &[NumberFormat] = &[Unorm, Snorm, Uscaled, Sscaled, Uint, Sint];
const HALF: &[NumberFormat] = &[Unorm, Snorm, Uscaled, Sscaled, Uint, Sint, Float];
const WHOLE: &[NumberFormat] = &[Uint, Sint, Float];

/// The first format number, the layout, and the numbers it counts through from there. The
/// numbers between them (30 to 35, 37 to 42, 46 and 47) are reserved.
const FORMATS: [(u32, &[u8], &[NumberFormat]); 15] = [
    (1, &[8], SMALL),
    (7, &[16], HALF),
    (14, &[8, 8], SMALL),
    (20, &[32], WHOLE),
    (23, &[16, 16], HALF),
    (36, &[11, 11, 10], &[Float]),
    (43, &[10, 11, 11], &[Float]),
    (44, &[2, 10, 10, 10], &[Unorm, Snorm]),
    (48, &[2, 10, 10, 10], &[Uint, Sint]),
    (50, &[10, 10, 10, 2], SMALL),
    (56, &[8, 8, 8, 8], SMALL),
    (62, &[32, 32], WHOLE),
    (65, &[16, 16, 16, 16], HALF),
    (72, &[32, 32, 32], WHOLE),
    (75, &[32, 32, 32, 32], WHOLE),
];

impl BufferFormat {
    /// The format a unified number names. `None` for 0, the reserved numbers and those that
    /// only images have.
    pub fn of(number: u32) -> Option<Self> {
        FORMATS.iter().find_map(|(first, widths, numbers)| {
            let number = *numbers.get(number.checked_sub(*first)? as usize)?;
            Some(Self { widths, number })
        })
    }

    pub fn bytes(self) -> u32 {
        self.widths
            .iter()
            .map(|width| u32::from(*width))
            .sum::<u32>()
            / u8::BITS
    }

    /// A component's first bit in the element, and its width.
    pub fn component(self, component: usize) -> Option<(u32, u32)> {
        let width = u32::from(*self.widths.get(component)?);
        let first = self.widths.iter().take(component);
        Some((first.map(|width| u32::from(*width)).sum(), width))
    }
}
