/// The part of a register an SDWA operand reads or writes.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SdwaSelect {
    Byte(u8),
    Word(u8),
    Dword,
}

/// What an SDWA write does with the destination bits it does not select.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SdwaUnused {
    Pad,
    SignExtend,
    Preserve,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SdwaControl {
    /// `None` for a compare, which writes a lane mask.
    pub destination: Option<(SdwaSelect, SdwaUnused)>,
    /// One per source the instruction encodes (one for VOP1, two for VOP2 and VOPC).
    pub sources: [Option<SdwaSelect>; 2],
    /// `sext`: each source's selected part is extended with its sign, not with zeros.
    pub sign: [bool; 2],
    /// Output scale: 0 none, 1 times two, 2 times four, 3 half.
    pub output: u8,
    pub clamp: bool,
}

/// The DPP16 dword's fields (the source modifiers are on the operands).
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct DppControl {
    /// `dpp_ctrl`: which lane each lane reads (quad_perm, row shifts and rotates, mirrors,
    /// row_share, row_xmask).
    pub pattern: u16,
    /// One bit per row of 16 lanes, and per bank of 4 lanes in a row, that writes.
    pub row_mask: u8,
    pub bank_mask: u8,
    /// `bound_ctrl`: a lane whose source is out of its row, or off, reads 0 and writes.
    pub bound_zero: bool,
    /// `fi`: a lane that is off is read as it is, not as out of bounds.
    pub fetch_inactive: bool,
}

/// The shape an image instruction addresses, which gfx10 encodes in the instruction. gfx7 only
/// has the `da` bit in its place.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum Dimension {
    D1,
    D2,
    D3,
    /// The faces of a cube: two coordinates and the face, which the program computes
    /// (`v_cubeid_f32`).
    Cube,
    D1Array,
    D2Array,
    D2Msaa,
    D2MsaaArray,
}

impl Dimension {
    /// The address registers of a load, a store or a plain sample: coordinates, then the
    /// layer, then the sample index.
    pub fn coordinates(self) -> u8 {
        match self {
            Self::D1 => 1,
            Self::D2 | Self::D1Array => 2,
            Self::D3 | Self::Cube | Self::D2Array | Self::D2Msaa => 3,
            Self::D2MsaaArray => 4,
        }
    }

    /// How many derivatives a sample takes each way: one per coordinate but the layer, two
    /// for a cube's faces (LLVM's `SIMG_Cube` has four gradients).
    pub fn derivatives(self) -> u8 {
        match self {
            Self::D1 | Self::D1Array => 1,
            Self::D3 => 3,
            _ => 2,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ImageControl {
    pub dimension: Dimension,
    pub data_mask: u8,
    /// How many address operands there are: one range, or in the non-sequential (NSA) form one
    /// single register per address.
    pub addresses: u8,
    /// How many address registers the form reads (`model::gfx10::image_addresses`).
    pub address_count: u8,
    /// `d16`: each channel of the data is 16 bits, two to a register.
    pub half_data: bool,
    /// `a16`: the coordinates and level are 16 bits, two to a register.
    pub half_addresses: bool,
    pub non_sequential: bool,
    pub unnormalized: bool,
    pub globally_coherent: bool,
    pub device_coherent: bool,
    pub system_coherent: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct BufferControl {
    pub offset: u16,
    pub offset_enable: bool,
    pub index_enable: bool,
    pub globally_coherent: bool,
    /// Bit 15. gfx7 uses the same bit for 64-bit addresses.
    pub device_coherent: bool,
    pub system_coherent: bool,
    /// A typed access's unified format (MTBUF bits 19-25); 0 for MUBUF.
    pub format: u8,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ExportTarget {
    Color(u8),
    /// `mrtz`: depth, stencil, sample mask and alpha, as `SPI_SHADER_Z_FORMAT` lays them out.
    Depth,
    /// `null`: the data goes nowhere; only the flags count.
    Null,
    Position(u8),
    Primitive,
    Parameter(u8),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Control {
    None,
    /// The 16-bit immediate of a scalar program instruction.
    Immediate(u16),
    /// `s_waitcnt`: the highest count of each kind that may still be outstanding. gfx10 spreads
    /// them over other bits than gfx7.
    Wait {
        vector_memory: u8,
        export: u8,
        scalar_memory: u8,
    },
    /// `s_sendmsg`.
    Message {
        id: u8,
        operation: u8,
        stream: u8,
    },
    /// Scalar loads: a signed offset in **bytes**. gfx7's immediate counts dwords.
    ScalarMemory {
        offset: i32,
        globally_coherent: bool,
        device_coherent: bool,
    },
    /// VOP3 result modifiers, with the same scale numbers as SDWA. `halves` (`op_sel`, 16-bit
    /// operations only): bits 0 to 2 pick each source's high half, bit 3 the destination's.
    Output {
        output: u8,
        clamp: bool,
        halves: u8,
    },
    Sdwa(SdwaControl),
    /// DPP16: the first source is read from another lane of the row (`translate/dpp.rs`).
    Dpp(DppControl),
    /// VOP3P: one bit per source in each field. `op_sel` picks the half the low result (or
    /// a mixed source) reads, `op_sel_hi` the half the high result reads (a mixed source:
    /// whether it is a 16-bit float). `neg_lo` and `neg_hi` negate those halves; for the mixed
    /// forms `neg_hi` is the absolute value.
    Packed {
        op_sel: u8,
        op_sel_hi: u8,
        neg_lo: u8,
        neg_hi: u8,
        clamp: bool,
    },
    Interpolate {
        attribute: u8,
        channel: u8,
    },
    /// `v_interp_p1ll_f16` and `v_interp_p2_f16`: the attribute, its channel and which half of
    /// it, and (p2) the half of the destination the 16-bit result goes to.
    HalfInterpolate {
        attribute: u8,
        channel: u8,
        high: bool,
        high_result: bool,
    },
    Buffer(BufferControl),
    Image(ImageControl),
    Export {
        target: ExportTarget,
        enable: u8,
        compressed: bool,
        done: bool,
        valid_mask: bool,
    },
}
