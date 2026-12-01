mod backend;
mod census;
mod constants;
mod formats;
mod model;
mod passes;
mod translate;

pub use census::Census;
pub use constants::{SLICE_WAVE_SIZE, SLICE_WORKGROUP_SIZE};
pub use model::gfx10;
pub use model::{
    AgcEffect, AgcProgram, AgcRegister, AgcSemantic, AgcShader, AgcSpecials, AgcStage, BinaryOp,
    BufferControl, BufferResource, BufferShape, Carry, ChannelSelect, Class, ColorFormat,
    CompiledShader, Control, Domain, DrawWord, EmbeddedProgram, Error, ExportControl, ExportTarget,
    FetchAttribute, FetchPlan, FetchShader, FetchedBuffer, FetchedResource, FetchedWord,
    FlowRefusal, FormattedLoad, Generation, ImageControl, ImageResource, ImageShape, IndexSource,
    Input, Instruction, Interpolation, LogicOp, Loop, Operand, Operation, Program, RangeCheck,
    ReadDword, ResourcePlan, SampleLevel, SamplerResource, ShaderBinary, ShaderRegisters,
    ShaderStage, ShapedImage, TernaryOp, UnaryOp, Value, ValueId, ValueKind, ValueType,
    VertexInput, WordPath, mnemonic,
};

use constants::{DWORD_BYTES, ERROR_WAVE64_ONLY, ERROR_WORKGROUP};

/// Decodes every instruction in `code`, including whatever follows `s_endpgm`.
pub fn disassemble(generation: Generation, code: &[u8]) -> Result<Vec<Instruction>, Error> {
    formats::decode_all(generation, code)
}

/// Decodes every instruction in a gfx10 program's code as gfx10 records, including whatever
/// follows `s_endpgm`. The wave size comes from the program's shader object.
pub fn disassemble_gfx10(
    wave: gfx10::WaveSize,
    code: &[u8],
) -> Result<Vec<gfx10::Instruction>, Error> {
    formats::gfx10::decode_all(wave, code)
}

/// Reads the program in an `.ags` file. `file` names it in errors.
pub fn read_agc_elf(file: &str, bytes: &[u8]) -> Result<AgcProgram, Error> {
    formats::agc::read_elf(file, bytes)
}

/// Reads the PS5 programs of a RIFF `SHDR` file. `file` names it in errors.
pub fn read_agc_effect(file: &str, bytes: &[u8]) -> Result<AgcEffect, Error> {
    formats::agc::read_effect(file, bytes)
}

/// Finds the PS5 programs an executable holds. `file` names it in errors.
pub fn find_agc_programs(file: &str, bytes: &[u8]) -> Result<Vec<AgcProgram>, Error> {
    formats::agc::find_programs(file, bytes)
}

/// Whether the translator has a rule for this instruction's opcode.
pub fn has_translation(instruction: &Instruction) -> bool {
    translate::has_translation(instruction)
}

/// The number of loops in a decoded program (headers that a backward branch names), or the
/// branch that makes a loop the translator refuses and why.
pub fn natural_loops(instructions: &[Instruction]) -> Result<usize, FlowRefusal> {
    translate::loop_plan(instructions).map(|plan| plan.latches.len())
}

/// Finds the shader binary-info records in a file's bytes and the code before each.
pub fn find_programs(bytes: &[u8]) -> Vec<EmbeddedProgram> {
    formats::find_programs(bytes)
}

/// Reads the attribute table of a fetch shader from its code, which ends at `s_setpc_b64`.
pub fn parse_fetch_shader(generation: Generation, code: &[u8]) -> Result<FetchShader, Error> {
    formats::parse_fetch_shader(generation, code)
}

/// Decodes one program and translates it to IR, before any pass runs.
pub fn decode(binary: &ShaderBinary) -> Result<Program, Error> {
    validate_metadata(binary)?;
    let instructions = formats::decode_program(binary.generation, binary.stage, &binary.code)?;
    translate::translate(binary, &instructions)
}

/// What a draw must work out before `compile` can translate a gfx10 program's formatted
/// loads. It needs only the number of user-data words, not their values or any shape.
pub fn fetch_plan(binary: &ShaderBinary) -> Result<FetchPlan, Error> {
    let mut planned = binary.clone();
    // A shape never changes how a later V# is worked out, so any one does. There are fewer
    // loads than dwords.
    planned.registers.buffer_shapes = vec![BufferShape::PLANNING; binary.code.len() / DWORD_BYTES];
    let program = decode(&planned)?;
    verify(&program)?;
    Ok(FetchPlan::new(program))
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
