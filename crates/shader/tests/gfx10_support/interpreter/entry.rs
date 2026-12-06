//! What the hardware loads before a program's first instruction.

use shader::ShaderRegisters;

use super::Machine;
use crate::gfx10_support::world::World;

/// `SPI_PS_INPUT_ENA`: the perspective-center weights, position x to w, the ancillary word.
const KNOWN_INPUTS: u32 = 0x2f02;
const ANCILLARY: u32 = 1 << 13;

impl<'a> Machine<'a> {
    /// A pixel program's start: each enabled input, in the hardware's order.
    pub fn pixel(world: &'a World, registers: &ShaderRegisters) -> Self {
        let enable = registers.ps_input_enable;
        let mut machine = Self::new(world, 0);
        let mut next = 0;
        let mut load = |values: &[u32]| {
            for value in values {
                machine.vector[next] = *value;
                next += 1;
            }
        };
        assert_eq!(enable & !KNOWN_INPUTS, 0, "inputs 0x{enable:x}");
        if enable & 2 != 0 {
            load(&world.weights.map(f32::to_bits));
        }
        for (axis, value) in world.position.iter().enumerate() {
            if enable >> (8 + axis) & 1 != 0 {
                load(&[value.to_bits()]);
            }
        }
        if enable & ANCILLARY != 0 {
            // The layer the primitive is drawn to, which a target's last bounds; sample 0 in
            // a draw that doesn't iterate samples; the class in bits 0-1.
            assert_eq!(registers.per_sample, Some(false));
            let last = registers.target_layers.expect("the target's layers") - 1;
            let class = registers.primitive_class.expect("a primitive class");
            load(&[world.layer.min(last) << 16 | class]);
        }
        machine
    }

    /// A vertex program's start: one vertex and one primitive in the wave.
    pub fn vertex(world: &'a World) -> Self {
        let mut machine = Self::new(world, 8);
        machine.scalar[3] = 0x0101;
        machine.vector[5] = world.vertex;
        machine.vector[8] = world.instance;
        machine
    }
}
