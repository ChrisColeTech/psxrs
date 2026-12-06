use std::collections::BTreeMap;

use super::ancillary::ancillary;
use super::kept_words::KeptWord;
use crate::constants::{
    PS_INPUT_ANCILLARY_BIT, PS_INPUT_BITS, PS_INPUT_POSITION_FIRST, PS_INPUT_POSITION_LAST,
    PS_INPUT_PULL_MODEL_BIT, PS_INPUT_PULL_MODEL_REGISTERS, SGPR_COUNT, USER_DATA_SGPRS,
    VERTEX_INSTANCE_REGISTER, VGPR_COUNT, gfx10,
};
use crate::model::{
    Generation, Input, Interpolation, Operand, ShaderBinary, ShaderRegisters, ShaderStage, ValueId,
    ValueKind,
};

/// What a register holds: nothing yet, a value the hardware loads at entry (made into an IR value
/// on first read), or a value an instruction wrote.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Slot {
    Undefined,
    Entry(ValueKind),
    Value(ValueId),
    /// A value the hardware loads whose draw fact wasn't supplied: holds nothing, and a read
    /// is refused for this reason.
    Missing(String),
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
    /// What `v_writelane_b32` put in one lane of a VGPR, by register and lane, until the
    /// register is written again (`gfx10/lane_slots.rs`).
    pub lanes: BTreeMap<(u8, u32), Kept>,
    /// A pixel program's `ds_write_addtid_b32` spills, by byte address (`gfx10/lane_spills.rs`).
    pub spills: BTreeMap<u32, Kept>,
    /// `Operand::Selected`: an SDWA instruction's selected sources and its unplaced result,
    /// for that instruction only (`sdwa.rs`).
    pub selected: [Slot; 3],
    /// Words a write under a predicate replaced with a value of another type (`kept_words.rs`).
    pub kept: Vec<KeptWord>,
    /// The SCC bits branches have taken their way by: the wave's on the hardware.
    pub scc_branches: Vec<ValueId>,
}

/// One lane `v_writelane_b32` wrote: a word, a lane bit, or (`None`) the high half of a lane
/// mask, which holds nothing readable; and the block predicate it was written under.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Kept {
    pub value: Option<ValueId>,
    pub written: ValueId,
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
            Operand::Selected(index) => self.selected.get_mut(usize::from(index)),
            _ => None,
        }
    }

    /// The register file as the hardware hands it to the program's first instruction (the
    /// first one after a gfx10 vertex program's prologue).
    pub fn entry(binary: &ShaderBinary) -> Self {
        let (stage, registers) = (binary.stage, &binary.registers);
        let (limit, vertex, instance) = match binary.generation {
            Generation::Gfx7 => (USER_DATA_SGPRS, 0, VERTEX_INSTANCE_REGISTER),
            Generation::Gfx10 => (
                gfx10::USER_DATA_SGPRS,
                gfx10::GEOMETRY_VERTEX_REGISTER,
                gfx10::GEOMETRY_INSTANCE_REGISTER,
            ),
        };
        // The draw call says how many SGPRs carry user data; the scalars the hardware loads
        // itself follow them.
        let user = u8::try_from(registers.user_sgprs.len())
            .unwrap_or(limit)
            .min(limit);
        let mut sgpr = vec![Slot::Undefined; SGPR_COUNT];
        for index in 0..user {
            let register = usize::from(binary.first_user_sgpr() + index);
            sgpr[register] = Slot::Entry(ValueKind::UserData(index));
        }
        if stage == ShaderStage::Pixel {
            sgpr[usize::from(user)] = Slot::Entry(ValueKind::Input(Input::PrimitiveMask));
        }
        let mut vgpr = vec![Slot::Undefined; VGPR_COUNT];
        match stage {
            // On gfx7, v1 and v2 hold the instance index divided by a step rate the draw sets;
            // they stay undefined until the draw's rates are an input here.
            ShaderStage::Vertex => {
                vgpr[vertex] = Slot::Entry(ValueKind::Input(Input::VertexId));
                vgpr[instance] = Slot::Entry(ValueKind::Input(Input::InstanceId));
            }
            ShaderStage::Compute => {
                let dispatch = registers.dispatch;
                let threads = dispatch.map_or(3, |dispatch| dispatch.thread_ids.min(3));
                for component in 0..threads {
                    vgpr[usize::from(component)] =
                        Slot::Entry(ValueKind::Input(Input::ThreadId(component)));
                }
                let loaded = dispatch.map_or([false; 3], |dispatch| dispatch.group_ids);
                let groups = (0_u8..).zip(loaded).filter(|(_, loaded)| *loaded);
                for (slot, (component, _)) in sgpr.iter_mut().skip(user.into()).zip(groups) {
                    *slot = Slot::Entry(ValueKind::Input(Input::GroupId(component)));
                }
            }
            ShaderStage::Pixel => Self::pixel_inputs(&mut vgpr, registers),
            ShaderStage::Mesh => Self::mesh_inputs(&mut sgpr, &mut vgpr),
        }
        Self {
            sgpr,
            vgpr,
            m0: Slot::Undefined,
            vcc_hi: Slot::Undefined,
            vcc: Slot::Undefined,
            exec: Slot::Undefined,
            scc: Slot::Undefined,
            lanes: BTreeMap::new(),
            spills: BTreeMap::new(),
            selected: [Slot::Undefined, Slot::Undefined, Slot::Undefined],
            kept: Vec::new(),
            scc_branches: Vec::new(),
        }
    }

    /// Enabled inputs are packed into consecutive VGPRs in bit order. Inputs this translator has
    /// no value for keep their registers but stay undefined, so a read of one fails by name.
    fn pixel_inputs(vgpr: &mut [Slot], registers: &ShaderRegisters) {
        let mut next = 0_usize;
        for bit in 0..PS_INPUT_BITS {
            if registers.ps_input_enable & (1 << bit) == 0 {
                continue;
            }
            if bit == PS_INPUT_ANCILLARY_BIT {
                vgpr[next] = ancillary(registers);
                next += 1;
            } else if let Some(mode) = barycentric_mode(bit) {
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
