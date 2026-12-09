//! `SPI_PS_INPUT_ENA`: enabled inputs are packed into consecutive VGPRs in bit order, and the
//! interpolation modes each bring a pair of barycentric weights. Inputs this translator has no
//! value for keep their registers but stay undefined, so a read of one fails by name.

use super::Slot;
use crate::constants::{
    PS_INPUT_ANCILLARY_BIT, PS_INPUT_BITS, PS_INPUT_FRONT_FACE_BIT, PS_INPUT_POSITION_FIRST,
    PS_INPUT_POSITION_LAST, PS_INPUT_PULL_MODEL_BIT, PS_INPUT_PULL_MODEL_REGISTERS,
};
use crate::model::{Input, Interpolation, ShaderRegisters, ValueKind};
use crate::translate::ancillary::ancillary;

/// `SPI_PS_INPUT_ENA` bits 0..=6 select barycentric pairs; bit 3 is the three-register pull
/// model.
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

pub(super) fn pixel_inputs(vgpr: &mut [Slot], registers: &ShaderRegisters) {
    let mut next = 0_usize;
    for bit in 0..PS_INPUT_BITS {
        if registers.ps_input_enable & (1 << bit) == 0 {
            continue;
        }
        let kind = match bit {
            PS_INPUT_ANCILLARY_BIT => {
                vgpr[next] = ancillary(registers);
                next += 1;
                continue;
            }
            PS_INPUT_FRONT_FACE_BIT => ValueKind::Input(Input::FrontFace),
            _ if barycentric_mode(bit).is_some() => {
                let mode = barycentric_mode(bit).unwrap_or(Interpolation::PerspectiveCenter);
                for component in 0..2 {
                    vgpr[next] =
                        Slot::Entry(ValueKind::Input(Input::Barycentric { mode, component }));
                    next += 1;
                }
                continue;
            }
            PS_INPUT_POSITION_FIRST..=PS_INPUT_POSITION_LAST => {
                let component = (bit - PS_INPUT_POSITION_FIRST) as u8;
                ValueKind::Input(Input::FragmentPosition(component))
            }
            PS_INPUT_PULL_MODEL_BIT => {
                next += usize::from(PS_INPUT_PULL_MODEL_REGISTERS);
                continue;
            }
            _ => {
                next += 1;
                continue;
            }
        };
        vgpr[next] = Slot::Entry(kind);
        next += 1;
    }
}
