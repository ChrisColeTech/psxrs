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

/// One layout's run of format numbers, for a program that reads the format at run time.
#[derive(Clone, Copy, Debug)]
pub struct Layout {
    /// The first format number.
    pub first: u32,
    /// How many numbers the layout has.
    pub count: u32,
    pub widths: &'static [u8],
    /// The code of the number format of `first` (`NumberFormat::code`); the next numbers' codes
    /// follow it, one each.
    pub first_code: u32,
}

impl NumberFormat {
    /// 0 unorm, 1 snorm, 2 uscaled, 3 sscaled, 4 uint, 5 sint, 6 float: odd means signed
    /// integers or their norms, 4 and 5 integer, 6 float.
    pub fn code(self) -> u32 {
        match self {
            Unorm => 0,
            Snorm => 1,
            Uscaled => 2,
            Sscaled => 3,
            Uint => 4,
            Sint => 5,
            Float => 6,
        }
    }
}

impl BufferFormat {
    /// Every layout and the format numbers it counts through.
    pub fn layouts() -> impl Iterator<Item = Layout> {
        FORMATS.iter().map(|(first, widths, numbers)| Layout {
            first: *first,
            count: numbers.len() as u32,
            widths,
            first_code: numbers.first().map_or(0, |number| number.code()),
        })
    }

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
