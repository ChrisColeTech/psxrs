mod backend;
mod census;
mod constants;
mod formats;
mod model;
mod passes;
mod translate;

pub use census::Census;
pub use constants::{SLICE_WAVE_SIZE, SLICE_WORKGROUP_SIZE};
pub use model::{
    BinaryOp, BufferControl, BufferResource, Class, CompiledShader, Control, EmbeddedProgram,
    Error, ExportControl, ExportTarget, Generation, ImageControl, ImageResource, Input,
    Instruction, Interpolation, Operand, Operation, Program, ResourcePlan, SamplerResource,
    ShaderBinary, ShaderRegisters, ShaderStage, UnaryOp, Value, ValueId, ValueKind, ValueType,
    mnemonic,
};

use constants::{ERROR_WAVE64_ONLY, ERROR_WORKGROUP};

/// Decodes every instruction in `code`, including whatever follows `s_endpgm`.
pub fn disassemble(generation: Generation, code: &[u8]) -> Result<Vec<Instruction>, Error> {
    formats::decode_all(generation, code)
}

/// Whether the translator has a rule for this instruction's opcode.
pub fn has_translation(instruction: &Instruction) -> bool {
    translate::has_translation(instruction)
}

/// Finds the shader binary-info records in a file's bytes and the code before each.
pub fn find_programs(bytes: &[u8]) -> Vec<EmbeddedProgram> {
    formats::find_programs(bytes)
}

/// Decodes one program and translates it to IR, before any pass runs.
pub fn decode(binary: &ShaderBinary) -> Result<Program, Error> {
    validate_metadata(binary)?;
    let instructions = formats::decode_program(binary.generation, &binary.code)?;
    translate::translate(binary, &instructions)
}

/// Checks a program's block shape, definition order and operand types.
pub fn verify(program: &Program) -> Result<(), Error> {
    passes::verify(program)
}

/// Decodes, translates, runs the passes and emits a Vulkan SPIR-V module.
pub fn compile(binary: &ShaderBinary) -> Result<CompiledShader, Error> {
    let mut ir = decode(binary)?;
    let analysis = passes::run(&mut ir, &binary.registers)?;
    let spirv = backend::emit(binary, &ir, &analysis)?;
    Ok(CompiledShader {
        ir,
        constants: analysis.discovery.constants,
        resources: analysis.discovery.resources,
        spirv,
    })
}

fn validate_metadata(binary: &ShaderBinary) -> Result<(), Error> {
    if binary.stage != ShaderStage::Compute {
        return Ok(());
    }
    if binary.registers.wave_size != SLICE_WAVE_SIZE {
        return Err(Error::InvalidMetadata(ERROR_WAVE64_ONLY));
    }
    if binary.registers.workgroup_size != SLICE_WORKGROUP_SIZE {
        return Err(Error::InvalidMetadata(ERROR_WORKGROUP));
    }
    Ok(())
}
