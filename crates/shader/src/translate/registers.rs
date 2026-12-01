use crate::constants::{
    PS_INPUT_BITS, PS_INPUT_PULL_MODEL_BIT, PS_INPUT_PULL_MODEL_REGISTERS, SGPR_COUNT,
    USER_DATA_SGPRS, VGPR_COUNT,
};
use crate::model::{Input, Interpolation, ShaderRegisters, ShaderStage, ValueId, ValueKind};

/// What a register holds: nothing yet, a value the hardware loads at entry (made into an IR value
/// on first read), or a value an instruction wrote.
#[derive(Clone, Debug)]
pub(super) enum Slot {
    Undefined,
    Entry(ValueKind),
    Value(ValueId),
}

pub(super) struct Registers {
    pub sgpr: Vec<Slot>,
    pub vgpr: Vec<Slot>,
    pub m0: Slot,
    /// The upper half of VCC as a plain word: a program's first instruction parks a literal
    /// there. Lane masks themselves are not kept in it.
    pub vcc_hi: Slot,
}

/// `SPI_PS_INPUT_ENA` bits 0..=6 select barycentric pairs; bit 3 is the three-register pull model.
fn barycentric_mode(bit: u32) -> Option<Interpolation> {
    Some(match bit {
        0 => Interpolation::PerspectiveSample,
        1 => Interpolation::PerspectiveCenter,
        2 => Interpolation::PerspectiveCentroid,
        4 => Interpolation::LinearSample,
        5 => Interpolation::LinearCenter,
        6 => Interpolation::LinearCentroid,
        _ => return None,
    })
}

impl Registers {
    /// The register file as the hardware hands it to the first instruction of `stage`.
    pub fn entry(stage: ShaderStage, registers: &ShaderRegisters) -> Self {
        let mut sgpr = vec![Slot::Undefined; SGPR_COUNT];
        for index in 0..USER_DATA_SGPRS {
            sgpr[usize::from(index)] = Slot::Entry(ValueKind::UserData(index));
        }
        let mut vgpr = vec![Slot::Undefined; VGPR_COUNT];
        match stage {
            ShaderStage::Vertex => vgpr[0] = Slot::Entry(ValueKind::Input(Input::VertexId)),
            ShaderStage::Compute => {
                for component in 0..3 {
                    vgpr[usize::from(component)] =
                        Slot::Entry(ValueKind::Input(Input::ThreadId(component)));
                }
            }
            ShaderStage::Pixel => Self::pixel_inputs(&mut vgpr, registers.ps_input_enable),
        }
        Self {
            sgpr,
            vgpr,
            m0: Slot::Undefined,
            vcc_hi: Slot::Undefined,
        }
    }

    /// Enabled inputs are packed into consecutive VGPRs in bit order. Inputs this translator has
    /// no value for keep their registers but stay undefined, so a read of one fails by name.
    fn pixel_inputs(vgpr: &mut [Slot], enable: u32) {
        let mut next = 0_usize;
        for bit in 0..PS_INPUT_BITS {
            if enable & (1 << bit) == 0 {
                continue;
            }
            if let Some(mode) = barycentric_mode(bit) {
                for component in 0..2 {
                    vgpr[next] =
                        Slot::Entry(ValueKind::Input(Input::Barycentric { mode, component }));
                    next += 1;
                }
            } else if bit == PS_INPUT_PULL_MODEL_BIT {
                next += usize::from(PS_INPUT_PULL_MODEL_REGISTERS);
            } else {
                next += 1;
            }
        }
    }
}
