mod backend;
mod constants;
mod formats;
mod model;
mod passes;

pub use constants::{SLICE_WAVE_SIZE, SLICE_WORKGROUP_SIZE};
pub use model::{
    BufferResource, CompiledShader, Error, Generation, Operation, Program, ResourcePlan,
    ShaderBinary, ShaderRegisters, ShaderStage, Value, ValueId, ValueKind, ValueType,
};

use constants::{ERROR_COMPUTE_ONLY, ERROR_WAVE64_ONLY, ERROR_WORKGROUP};

pub fn decode(binary: &ShaderBinary) -> Result<Program, Error> {
    validate_metadata(binary)?;
    match binary.generation {
        Generation::Gfx7 => formats::decode_gfx7(&binary.code),
        Generation::Gfx10 => formats::decode_gfx10(&binary.code),
    }
}

pub fn compile(binary: &ShaderBinary) -> Result<CompiledShader, Error> {
    let ir = decode(binary)?;
    let discovery = passes::run(&ir, &binary.registers)?;
    let spirv = backend::emit(&ir, &discovery.resources)?;
    Ok(CompiledShader {
        ir,
        constants: discovery.constants,
        resources: discovery.resources,
        spirv,
    })
}

fn validate_metadata(binary: &ShaderBinary) -> Result<(), Error> {
    if binary.stage != ShaderStage::Compute {
        return Err(Error::InvalidMetadata(ERROR_COMPUTE_ONLY));
    }
    if binary.registers.wave_size != SLICE_WAVE_SIZE {
        return Err(Error::InvalidMetadata(ERROR_WAVE64_ONLY));
    }
    if binary.registers.workgroup_size != SLICE_WORKGROUP_SIZE {
        return Err(Error::InvalidMetadata(ERROR_WORKGROUP));
    }
    Ok(())
}
