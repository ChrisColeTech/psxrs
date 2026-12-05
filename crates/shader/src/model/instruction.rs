use super::{Dpp, Half, HalfInterpolation, ImageShape, LaneFlags, Packed, Sdwa};
use crate::constants::gfx10::IMAGE_ADDRESSES;
use crate::constants::gfx10_opcodes::OPERATIONS;
use crate::constants::opcodes::OPCODE_NAMES;

/// Instruction families after decoding. VOP2, VOP1, VOPC and VOP3 share `Vop` and one opcode space.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum Class {
    Sop2,
    Sopk,
    Sop1,
    Sopc,
    Sopp,
    Smrd,
    Vop,
    Vintrp,
    Ds,
    Mubuf,
    Mtbuf,
    Mimg,
    Exp,
    /// A two-dword class in no public table (prefix 110011); nothing translates it.
    Extended,
    /// An operation gfx7 lacks or defines differently. `opcode` is its row in the gfx10
    /// opcode table.
    Gfx10,
}

impl Class {
    pub fn tag(self) -> &'static str {
        match self {
            Self::Sop2 => "sop2",
            Self::Sopk => "sopk",
            Self::Sop1 => "sop1",
            Self::Sopc => "sopc",
            Self::Sopp => "sopp",
            Self::Smrd => "smrd",
            Self::Vop => "vop",
            Self::Vintrp => "vintrp",
            Self::Ds => "ds",
            Self::Mubuf => "mubuf",
            Self::Mtbuf => "mtbuf",
            Self::Mimg => "mimg",
            Self::Exp => "exp",
            Self::Extended => "extended",
            Self::Gfx10 => "gfx10",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Operand {
    None,
    Sgpr(u8),
    Vgpr(u8),
    VccLo,
    VccHi,
    M0,
    ExecLo,
    ExecHi,
    Vccz,
    Execz,
    Scc,
    /// An inline integer, an inline float or the literal dword, as its 32 bits.
    Constant(u32),
    /// Operand 249 and the dword that follows the instruction for it. One compute program in
    /// the dumps uses it; no table says what it denotes, so nothing translates it.
    Tagged(u32),
    /// An operand number with no meaning assigned here.
    Special(u16),
    /// A word only the translator makes: the selected part of an SDWA source (0, 1) or the
    /// result before it is placed (2). No decoder gives it.
    Selected(u8),
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct BufferControl {
    pub offset: u16,
    pub offset_enable: bool,
    pub index_enable: bool,
    pub globally_coherent: bool,
    pub address64: bool,
    pub system_coherent: bool,
    pub texture_fail: bool,
    pub data_format: u8,
    pub number_format: u8,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct ImageControl {
    pub data_mask: u8,
    pub unnormalized: bool,
    pub globally_coherent: bool,
    pub declare_array: bool,
    pub short_descriptor: bool,
    pub texture_fail: bool,
    pub lod_warning: bool,
    pub system_coherent: bool,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct ExportControl {
    pub enable: u8,
    pub target: u8,
    pub compressed: bool,
    pub done: bool,
    pub valid_mask: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Control {
    None,
    /// SOPK and SOPP `simm16`.
    Immediate(u16),
    /// VOP3 source and result modifiers; `absolute` and `negate` hold one bit per source.
    Modifiers {
        absolute: u8,
        negate: u8,
        clamp: bool,
        output: u8,
    },
    /// gfx10: parts of the sources and of the destination (`translate/sdwa.rs`).
    Sdwa(Sdwa),
    /// gfx10 lane reads: DPP16 (`translate/dpp.rs`), and the permlanes' `op_sel` bits.
    Dpp(Dpp),
    Permlane(LaneFlags),
    /// gfx10 `v_interp_*_f16` (`translate/gfx10/half_interpolation.rs`).
    HalfInterpolate(HalfInterpolation),
    /// gfx10 VOP3P (`translate/gfx10/packed.rs`).
    Packed(Packed),
    /// gfx10 16-bit float operations (`translate/gfx10/half_ops.rs`).
    Half(Half),
    Interpolate {
        attribute: u8,
        channel: u8,
    },
    Buffer(BufferControl),
    Image(ImageControl),
    ShapedImage(ShapedImage),
    Export(ExportControl),
}

/// A gfx10 image access. The instruction says which shape it addresses, and lists each of its
/// address registers.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ShapedImage {
    pub shape: ImageShape,
    pub data_mask: u8,
    /// The address registers in order (`model::gfx10::image_addresses`); `count` are used.
    pub addresses: [u8; IMAGE_ADDRESSES],
    pub count: u8,
    /// `d16`: two 16-bit channels to a data register.
    pub half_data: bool,
    /// `a16`: the address registers from this one on hold two 16-bit addresses each, low
    /// half first.
    pub halves_from: Option<u8>,
    /// The instruction addresses a cube's faces (`dim:CUBE`), not a 2D array's layers.
    pub cube: bool,
}

impl ShapedImage {
    pub fn addresses(&self) -> &[u8] {
        &self.addresses[..usize::from(self.count)]
    }
}

/// One decoded instruction. Memory classes use `destination` for the data register and
/// `sources` for address, resource and sampler (or scalar offset), in that order.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Instruction {
    pub offset: usize,
    pub dwords: u8,
    pub class: Class,
    pub opcode: u16,
    pub destination: Operand,
    pub sources: [Operand; 4],
    pub control: Control,
}

impl Instruction {
    /// The mnemonic from the opcode table, or the class and number when the table has no row.
    pub fn mnemonic(&self) -> String {
        mnemonic(self.class, self.opcode)
    }
}

pub fn mnemonic(class: Class, opcode: u16) -> String {
    if class == Class::Gfx10
        && let Some(row) = OPERATIONS.get(usize::from(opcode))
    {
        return row.mnemonic.to_owned();
    }
    OPCODE_NAMES
        .iter()
        .find(|(tag, number, _)| *tag == class.tag() && *number == opcode)
        .map_or_else(
            || format!("{}#{opcode}", class.tag()),
            |(_, _, name)| (*name).to_owned(),
        )
}
