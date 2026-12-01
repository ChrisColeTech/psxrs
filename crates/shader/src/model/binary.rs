use crate::constants::{SLICE_WAVE_SIZE, SLICE_WORKGROUP_SIZE};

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

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ShaderStage {
    Vertex,
    Pixel,
    Compute,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ShaderRegisters {
    pub user_sgprs: Vec<u32>,
    pub workgroup_size: [u32; 3],
    pub wave_size: u32,
    /// `SPI_PS_INPUT_ENA`: which inputs the hardware loads into a pixel shader's first VGPRs.
    pub ps_input_enable: u32,
}

impl ShaderRegisters {
    pub fn graphics(user_sgprs: Vec<u32>, ps_input_enable: u32) -> Self {
        Self {
            ps_input_enable,
            ..Self::compute(user_sgprs)
        }
    }

    pub fn compute(user_sgprs: Vec<u32>) -> Self {
        Self {
            user_sgprs,
            workgroup_size: SLICE_WORKGROUP_SIZE,
            wave_size: SLICE_WAVE_SIZE,
            ps_input_enable: 0,
        }
    }
}

/// A shader binary-info record found inside a file, and where its code is.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EmbeddedProgram {
    /// Byte offset of the record's signature.
    pub info_offset: usize,
    /// Byte offset of the first instruction, when the code sits directly before the record.
    pub code_offset: Option<usize>,
    pub code_bytes: usize,
    /// The record's four-bit shader type field, as stored.
    pub kind: u8,
    pub version: u8,
    pub hash: u64,
    pub crc32: u32,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ShaderBinary {
    pub generation: Generation,
    pub stage: ShaderStage,
    pub code: Vec<u8>,
    pub registers: ShaderRegisters,
}
