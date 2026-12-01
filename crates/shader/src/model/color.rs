/// How a gfx10 pixel program hands a colour to its target: one value of
/// `SPI_SHADER_COL_FORMAT`. The 16-bit formats are compressed exports.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ColorFormat {
    Red32,
    RedGreen32,
    RedAlpha32,
    Float16,
    Unorm16,
    Snorm16,
    Uint16,
    Sint16,
    All32,
}

const FORMAT_BITS: u32 = 4;
const FORMAT_MASK: u32 = 0xf;

impl ColorFormat {
    /// The format of colour target `index` in the register. `None` is "nothing is exported".
    pub fn of(register: u32, index: u8) -> Option<Self> {
        let field = register.checked_shr(u32::from(index) * FORMAT_BITS)? & FORMAT_MASK;
        Some(match field {
            1 => Self::Red32,
            2 => Self::RedGreen32,
            3 => Self::RedAlpha32,
            4 => Self::Float16,
            5 => Self::Unorm16,
            6 => Self::Snorm16,
            7 => Self::Uint16,
            8 => Self::Sint16,
            9 => Self::All32,
            _ => return None,
        })
    }

    pub fn is_compressed(self) -> bool {
        !matches!(
            self,
            Self::Red32 | Self::RedGreen32 | Self::RedAlpha32 | Self::All32
        )
    }

    /// The channels the target takes, as an export's enable mask.
    pub fn channels(self) -> u8 {
        match self {
            Self::Red32 => 0b0001,
            Self::RedGreen32 => 0b0011,
            Self::RedAlpha32 => 0b1001,
            _ => 0b1111,
        }
    }

    /// Whether the channels are integers, so the target's format must be one too. The 32-bit
    /// formats pass raw bits, and only the target says how it reads them.
    pub fn is_integer(self) -> bool {
        matches!(self, Self::Uint16 | Self::Sint16)
    }
}
