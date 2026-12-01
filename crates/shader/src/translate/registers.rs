use crate::constants::{
    PS_INPUT_BITS, PS_INPUT_POSITION_FIRST, PS_INPUT_POSITION_LAST, PS_INPUT_PULL_MODEL_BIT,
    PS_INPUT_PULL_MODEL_REGISTERS, SGPR_COUNT, USER_DATA_SGPRS, VERTEX_INSTANCE_REGISTER,
    VGPR_COUNT,
};
use crate::model::{
    Input, Interpolation, Operand, ShaderRegisters, ShaderStage, ValueId, ValueKind,
};

/// What a register holds: nothing yet, a value the hardware loads at entry (made into an IR value
/// on first read), or a value an instruction wrote.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Slot {
    Undefined,
    Entry(ValueKind),
    Value(ValueId),
}

#[derive(Clone)]
pub(super) struct Registers {
    pub sgpr: Vec<Slot>,
    pub vgpr: Vec<Slot>,
    pub m0: Slot,
    /// The upper half of VCC as a plain word: a program's first instruction parks a literal
    /// there. Lane masks themselves are not kept in it.
    pub vcc_hi: Slot,
    /// This lane's bit of VCC, of EXEC, and SCC.
    pub vcc: Slot,
    pub exec: Slot,
    pub scc: Slot,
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
    /// Every register the translator tracks, by the operand that names it.
    pub fn names() -> impl Iterator<Item = Operand> {
        let scalars = (0..SGPR_COUNT).filter_map(|index| u8::try_from(index).ok());
        let vectors = (0..VGPR_COUNT).filter_map(|index| u8::try_from(index).ok());
        let masks = [
            Operand::M0,
            Operand::VccHi,
            Operand::VccLo,
            Operand::ExecLo,
            Operand::Scc,
        ];
        scalars
            .map(Operand::Sgpr)
            .chain(vectors.map(Operand::Vgpr))
            .chain(masks)
    }

    pub fn slot(&mut self, operand: Operand) -> Option<&mut Slot> {
        match operand {
            Operand::Sgpr(index) => self.sgpr.get_mut(usize::from(index)),
            Operand::Vgpr(index) => self.vgpr.get_mut(usize::from(index)),
            Operand::M0 => Some(&mut self.m0),
            Operand::VccHi => Some(&mut self.vcc_hi),
            Operand::VccLo => Some(&mut self.vcc),
            Operand::ExecLo => Some(&mut self.exec),
            Operand::Scc => Some(&mut self.scc),
            _ => None,
        }
    }

    /// The register file as the hardware hands it to the first instruction of `stage`.
    pub fn entry(stage: ShaderStage, registers: &ShaderRegisters) -> Self {
        // The draw call says how many SGPRs carry user data; the scalars the hardware loads
        // itself follow them.
        let user = u8::try_from(registers.user_sgprs.len())
            .unwrap_or(USER_DATA_SGPRS)
            .min(USER_DATA_SGPRS);
        let mut sgpr = vec![Slot::Undefined; SGPR_COUNT];
        for index in 0..user {
            sgpr[usize::from(index)] = Slot::Entry(ValueKind::UserData(index));
        }
        if stage == ShaderStage::Pixel {
            sgpr[usize::from(user)] = Slot::Entry(ValueKind::Input(Input::PrimitiveMask));
        }
        let mut vgpr = vec![Slot::Undefined; VGPR_COUNT];
        match stage {
            // v1 and v2 hold the instance index divided by a step rate the draw sets; they
            // stay undefined until the draw's rates are an input here.
            ShaderStage::Vertex => {
                vgpr[0] = Slot::Entry(ValueKind::Input(Input::VertexId));
                vgpr[VERTEX_INSTANCE_REGISTER] = Slot::Entry(ValueKind::Input(Input::InstanceId));
            }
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
            vcc: Slot::Undefined,
            exec: Slot::Undefined,
            scc: Slot::Undefined,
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
            } else if (PS_INPUT_POSITION_FIRST..=PS_INPUT_POSITION_LAST).contains(&bit) {
                let component = (bit - PS_INPUT_POSITION_FIRST) as u8;
                vgpr[next] = Slot::Entry(ValueKind::Input(Input::FragmentPosition(component)));
                next += 1;
            } else if bit == PS_INPUT_PULL_MODEL_BIT {
                next += usize::from(PS_INPUT_PULL_MODEL_REGISTERS);
            } else {
                next += 1;
            }
        }
    }
}
