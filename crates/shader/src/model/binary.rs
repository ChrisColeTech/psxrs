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

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ShaderBinary {
    pub generation: Generation,
    pub stage: ShaderStage,
    pub code: Vec<u8>,
    pub registers: ShaderRegisters,
}
