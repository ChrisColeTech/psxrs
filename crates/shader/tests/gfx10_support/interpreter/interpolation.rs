//! 16-bit interpolation from the ISA text and rps5e's reading (`interp_f16`): each vertex's
//! word of the channel holds two 16-bit floats; `P0` is the first vertex's half, `P10` and
//! `P20` the others' minus it rounded to 16 bits. `p1ll` is `P10 * I + P0` rounded once to 32
//! bits; `p2` is `P20 * J + p1` rounded once to 16 bits, in the half `op_sel` bit 3 names.

use shader::gfx10::{Control, Instruction, Register};

use super::Machine;
use super::float::{half_nearest, half_to_float};
use super::packed::{half_of, two_sum};

impl Machine<'_> {
    pub(super) fn half_interpolation(&mut self, instruction: &Instruction) {
        let Control::HalfInterpolate {
            attribute,
            channel,
            high,
            high_result,
        } = instruction.control
        else {
            panic!("{instruction:?}");
        };
        let Some(Register::Vgpr(destination)) = instruction.destination.map(|it| it.register)
        else {
            panic!("{instruction:?}");
        };
        if !self.on() {
            return;
        }
        let half = |vertex: u8| {
            let word = self.world.vertex_word(attribute, channel, vertex);
            half_to_float(if high { word >> 16 } else { word & 0xffff })
        };
        let first = half(0);
        let difference = |vertex: u8| half_to_float(half_nearest(half(vertex) - first));
        let weight = f32::from_bits(self.word(&instruction.sources[0]));
        let destination = usize::from(destination);
        if instruction.mnemonic() == "v_interp_p1ll_f16" {
            self.vector[destination] = difference(1).mul_add(weight, first).to_bits();
            return;
        }
        let partial = f32::from_bits(self.word(&instruction.sources[1]));
        // A 16-bit float times a 32-bit one is exact in 64 bits.
        let product = f64::from(difference(2)) * f64::from(weight);
        let (sum, error) = two_sum(product, f64::from(partial));
        let bits = half_of(sum, error);
        let old = self.vector[destination];
        self.vector[destination] = match high_result {
            true => old & 0xffff | bits << 16,
            false => old & 0xffff_0000 | bits,
        };
    }
}
