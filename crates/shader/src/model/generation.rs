//! Which GPU generation a program is for.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Generation {
    Gfx7,
    Gfx10,
}

impl std::fmt::Display for Generation {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Gfx7 => formatter.write_str("gfx7"),
            Self::Gfx10 => formatter.write_str("gfx10"),
        }
    }
}

impl Generation {
    /// The bits of a descriptor's or a pointer's high word that are part of its base address:
    /// a gfx7 V#'s base is 40 bits (`GFX7_ADDRESS_HIGH_MASK`), gfx10's 48
    /// (`ADDRESS_HIGH_MASK`). The rest of the word is stride and other fields.
    pub fn address_high_mask(self) -> u32 {
        match self {
            Self::Gfx7 => crate::constants::GFX7_ADDRESS_HIGH_MASK,
            Self::Gfx10 => crate::constants::gfx10::ADDRESS_HIGH_MASK,
        }
    }
}
