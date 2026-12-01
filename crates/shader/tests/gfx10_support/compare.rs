//! Compares what a program's translation exports with what the interpreter exports.

use std::collections::{BTreeMap, BTreeSet};

use shader::gfx10::{self, WaveSize};
use shader::{
    ColorFormat, CompiledShader, ExportTarget, ShaderBinary, ShaderStage, compile,
    disassemble_gfx10,
};

use super::evaluator;
use super::interpreter::{Export, Machine, half_to_float, normalized};
use super::world::{World, same};

pub struct Program {
    pub binary: ShaderBinary,
    pub compiled: CompiledShader,
    /// Every instruction, with the prologue and any padding.
    pub decoded: Vec<gfx10::Instruction>,
}

/// Both sides' exports in one world, when they agree.
pub struct Agreement {
    pub discarded: bool,
    /// The bytes stored, by address.
    pub writes: BTreeMap<u64, u8>,
    pub exports: Vec<(ExportTarget, [Option<u32>; 4])>,
    /// The offsets of the instructions met while the lane was on.
    pub met: BTreeSet<usize>,
}

fn target(target: gfx10::ExportTarget) -> Option<ExportTarget> {
    Some(match target {
        gfx10::ExportTarget::Color(index) => ExportTarget::RenderTarget(index),
        gfx10::ExportTarget::Position(1) => ExportTarget::Layer,
        gfx10::ExportTarget::Position(index) => ExportTarget::Position(index),
        gfx10::ExportTarget::Parameter(index) => ExportTarget::Parameter(index),
        // The prologue's, which the translation leaves to Vulkan.
        gfx10::ExportTarget::Primitive => return None,
    })
}

impl Program {
    pub fn new(binary: ShaderBinary) -> Self {
        let compiled = compile(&binary).unwrap_or_else(|error| panic!("{error}"));
        let decoded = disassemble_gfx10(WaveSize::Wave64, &binary.code).expect("decodes");
        Self {
            binary,
            compiled,
            decoded,
        }
    }

    /// Whether the translation's channel is the 16 bits or the word the hardware exports.
    fn channel(&self, export: &Export, channel: usize, found: u32) -> bool {
        if !export.compressed {
            return same(found, export.registers[channel]);
        }
        let gfx10::ExportTarget::Color(index) = export.target else {
            panic!("a compressed {:?}", export.target);
        };
        let register = export.registers[channel / 2];
        let half = register >> (16 * (channel % 2)) & 0xffff;
        let float = f32::from_bits(found);
        match ColorFormat::of(self.binary.registers.color_formats, index) {
            Some(ColorFormat::Float16) => same(found, half_to_float(half).to_bits()),
            Some(ColorFormat::Unorm16) => normalized(float, false) == half,
            Some(ColorFormat::Snorm16) => {
                normalized(float, true) == half || (half == 0x8000 && float == -1.0)
            }
            Some(ColorFormat::Uint16) => found == half,
            Some(ColorFormat::Sint16) => found == i32::from(half as u16 as i16) as u32,
            other => panic!("{other:?}"),
        }
    }

    /// The registers of a pixel program's first export, as the interpreter exports them with
    /// 32-bit denormals flushed or kept.
    pub fn interpreted(&self, world: &World, flush: bool) -> [u32; 4] {
        let mut machine = Machine::pixel(world, self.binary.registers.ps_input_enable);
        machine.flush = flush;
        machine.run(&self.decoded);
        machine.exports[0].registers
    }

    pub fn compare(&self, world: &World) -> Result<Agreement, String> {
        let mut machine = match self.binary.stage {
            ShaderStage::Pixel => Machine::pixel(world, self.binary.registers.ps_input_enable),
            ShaderStage::Vertex => Machine::vertex(world),
            ShaderStage::Compute => {
                let entry = self.binary.registers.dispatch.as_ref();
                Machine::compute(world, entry.expect("an entry state"))
            }
        };
        machine.run(&self.decoded);
        let found = evaluator::run(&self.compiled.ir, world);
        if machine.discarded != found.discarded {
            let (theirs, ours) = (machine.discarded, found.discarded);
            return Err(format!(
                "discarded: {theirs} interpreted, {ours} translated"
            ));
        }
        if machine.writes != found.writes {
            let different =
                |address: &&u64| machine.writes.get(*address) != found.writes.get(*address);
            let mut addresses = machine.writes.keys().chain(found.writes.keys());
            let address = addresses.find(different).expect("a difference");
            let (theirs, ours) = (machine.writes.get(address), found.writes.get(address));
            return Err(format!(
                "byte {address:x}: {theirs:02x?} interpreted, {ours:02x?} translated"
            ));
        }
        let agreement = Agreement {
            discarded: found.discarded,
            writes: found.writes,
            exports: found.exports,
            met: std::mem::take(&mut machine.met),
        };
        if agreement.discarded {
            return Ok(agreement);
        }
        let expected = machine.exports.iter();
        // Every program that exports its layer exports nothing else there. A target with one
        // layer has no choice to export.
        let layers = self.binary.registers.target_layers;
        let expected: Vec<(ExportTarget, &Export)> = expected
            .filter(|export| export.target != gfx10::ExportTarget::Position(1) || layers != Some(1))
            .filter(|export| export.enable != 0)
            .filter_map(|export| Some((target(export.target)?, export)))
            .collect();
        if expected.len() != agreement.exports.len() {
            let (theirs, ours) = (expected.len(), agreement.exports.len());
            return Err(format!("{theirs} exports interpreted, {ours} translated"));
        }
        for ((wanted, export), (found, values)) in expected.iter().zip(&agreement.exports) {
            if wanted != found {
                return Err(format!("{wanted:?} interpreted, {found:?} translated"));
            }
            if *wanted == ExportTarget::Layer {
                let last = layers.map_or(0, |layers| layers - 1);
                let layer = (export.registers[2] & 0x7ff).min(last);
                if *values != [Some(layer), None, None, None] {
                    return Err(format!("layer {layer} interpreted, {values:x?} translated"));
                }
                continue;
            }
            for (channel, value) in values.iter().enumerate() {
                let enabled = if export.compressed {
                    export.enable >> (channel / 2 * 2) & 0b11 != 0
                } else {
                    export.enable >> channel & 1 != 0
                };
                let agrees = match value {
                    Some(value) => enabled && self.channel(export, channel, *value),
                    None => !enabled,
                };
                if !agrees {
                    let registers = export.registers;
                    return Err(format!(
                        "{wanted:?} channel {channel}: registers {registers:08x?} interpreted, \
                         {value:08x?} translated"
                    ));
                }
            }
        }
        Ok(agreement)
    }
}
