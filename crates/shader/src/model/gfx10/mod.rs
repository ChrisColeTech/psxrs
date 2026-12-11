//! gfx10 instructions. They have their own records because gfx10 gives numbers and fields
//! other meanings than gfx7: nothing here is a gfx7 record with new values.

mod buffer_format;
mod control;
mod image_addresses;
mod operand;

pub use buffer_format::{BufferFormat, Layout, NumberFormat};
pub use control::{
    BufferControl, Control, Dimension, DppControl, ExportTarget, ImageControl, SdwaControl,
    SdwaSelect, SdwaUnused,
};
pub use image_addresses::{ATOMICS, half_addresses, image_addresses};
pub use operand::{Operand, Register};

use crate::constants::gfx10::MASK_WIDTH;

/// How many lanes a wave has. It decides how wide a lane mask is: EXEC, VCC, and the scalar
/// registers that hold masks.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WaveSize {
    Wave32,
    Wave64,
}

impl WaveSize {
    pub fn lanes(self) -> u32 {
        match self {
            Self::Wave32 => 32,
            Self::Wave64 => 64,
        }
    }

    /// A table width in dwords, with the lane-mask width filled in.
    pub(crate) fn dwords(self, width: u8) -> u8 {
        match (width, self) {
            (MASK_WIDTH, Self::Wave32) => 1,
            (MASK_WIDTH, Self::Wave64) => 2,
            (dwords, _) => dwords,
        }
    }
}

/// The instruction layouts this decoder reads.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum Encoding {
    Sop2,
    Sop1,
    Sopc,
    Sopp,
    /// A destination and a 16-bit immediate (`Control::Immediate`).
    Sopk,
    Smem,
    Vop1,
    Vop2,
    Vopc,
    /// `opcode` is the number in the VOP3 space, which also holds the short opcodes.
    Vop3,
    /// Packed and mixed 16-bit math (`Control::Packed`).
    Vop3p,
    Vintrp,
    Mubuf,
    /// Typed buffer loads: `BufferControl::format` is the instruction's format.
    Mtbuf,
    Mimg,
    Exp,
    /// Global loads: `Control::Immediate` holds the signed 12-bit offset as encoded.
    Flat,
    /// The data share: `Control::Immediate` holds the two offsets, the second in the high byte.
    Ds,
}

/// One row of the gfx10 opcode table.
#[derive(Debug, Eq, PartialEq)]
pub struct Operation {
    pub(crate) class: &'static str,
    /// The number in `class`: for a short opcode in VOP3 form, the short number.
    pub(crate) number: u16,
    pub mnemonic: &'static str,
    pub(crate) output: u8,
    pub(crate) inputs: [u8; 3],
    /// `a` and `n` sources may be absolute or negated; `o` the result may be scaled or
    /// clamped; `s` and `l` the SDWA and VOP3 forms exist; `K` and `k` a literal is the second
    /// or last source; `c` a carry mask is also written; `x` only EXEC is written; `r` the
    /// result is a scalar register; `w` the data register is read; `p` (VOP3P) every source
    /// is two 16-bit halves; `h` (VOP3P) a source is a 16-bit float when its `op_sel_hi` bit
    /// is set, else a 32-bit float; `f` the sources are 16-bit floats; `F` the result is a
    /// 16-bit value written to one half of the destination (`translate/gfx10/half_ops.rs`);
    /// `L` (permlanes) `op_sel` bits 0 and 1 are `fi` and `bound_ctrl`; `I` (16-bit
    /// interpolation) the first source field is an attribute, channel and half.
    pub(crate) flags: &'static str,
}

impl Operation {
    pub(crate) fn has(&self, flag: char) -> bool {
        self.flags.contains(flag)
    }

    /// Whether the opcode writes EXEC and nothing else, as every gfx10 `v_cmpx_*` does.
    pub fn writes_only_exec(&self) -> bool {
        self.has('x')
    }
}

/// One decoded instruction. `sources` are in assembly order; a memory class lists its data
/// (when it is read), its address, its resource, and then its sampler or scalar offset.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Instruction {
    pub offset: usize,
    pub dwords: u8,
    pub encoding: Encoding,
    /// The opcode number as gfx10 encodes it, in this encoding's own numbering.
    pub opcode: u16,
    pub operation: &'static Operation,
    pub destination: Option<Operand>,
    /// The carry mask an addition also writes.
    pub carry: Option<Operand>,
    pub sources: Vec<Operand>,
    pub control: Control,
}

impl Instruction {
    pub fn mnemonic(&self) -> &'static str {
        self.operation.mnemonic
    }
}
