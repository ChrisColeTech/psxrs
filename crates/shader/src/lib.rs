mod backend;
mod census;
mod constants;
mod formats;
mod model;
mod passes;
mod translate;
mod wave;

pub use census::Census;
pub use constants::guest_map;
pub use constants::wave as wave_layout;
pub use constants::{COLOR_IN_ORDER, COLOR_SWAPPED_ORDER, SLICE_WAVE_SIZE, SLICE_WORKGROUP_SIZE};
pub use model::gfx10;
pub use model::{
    AgcEffect, AgcProgram, AgcPrograms, AgcRegister, AgcSemantic, AgcShader, AgcSpecials, AgcStage,
    BinaryOp, BoundMemory, BufferControl, BufferResource, BufferShape, BuiltFormat,
    BuiltImageResource, BuiltResource, ByteRead, Carry, ChannelSelect, CheckedDispatch, Class,
    ColorFormat, CompiledShader, Control, DispatchEntry, DispatchInputs, DispatchMemory,
    DispatchModule, DispatchSize, Domain, DrawWord, DwordUpdate, EmbeddedProgram, Error,
    ExportControl, ExportTarget, FetchAttribute, FetchPlan, FetchShader, FetchedBuffer,
    FetchedResource, FetchedWord, FlowRefusal, FormattedLoad, Generation, ImageControl,
    ImageResource, ImageShape, IndexSource, Input, Instruction, Interpolation, LogicOp, Loop,
    MemoryAccess, MemoryRange, MeshShape, Operand, Operation, OtherAccess, OtherWork, Place,
    Program, RangeCheck, ReadDword, RecordAccess, ResourcePlan, SampleLevel, SampleOp,
    SamplerResource, ShaderBinary, ShaderRegisters, ShaderStage, ShapedImage, SharedOp, SlotStore,
    SubgroupOp, TableImageResource, TableImages, TableSamplerResource, TernaryOp, TexelAtomic,
    TexelNumber, UnaryOp, UntypedFormat, UserReads, UserWord, Value, ValueId, ValueKind, ValueType,
    VertexInput, WordPath, Work, mnemonic,
};
pub use wave::{WaveEntry, WaveImage, WaveModule, compile_wave};

use constants::{
    DWORD_BYTES, ERROR_BUFFER_FORM, ERROR_NOT_COMPUTE, ERROR_UNCHECKED_STORE, ERROR_WAVE_SIZE,
    WAVE32_LANES,
};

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

/// Lowers one decoded gfx10 instruction to the record the translator takes, or refuses it by
/// name. `has_translation` then says whether the translator has a rule for the record.
pub fn lower_gfx10(instruction: &gfx10::Instruction) -> Result<Instruction, Error> {
    formats::gfx10::lower_one(instruction)
}

/// Reads the program in an `.ags` file. `file` names it in errors.
pub fn read_agc_elf(file: &str, bytes: &[u8]) -> Result<AgcProgram, Error> {
    formats::agc::read_elf(file, bytes)
}

/// Reads the PS5 programs of a RIFF `SHDR` file. `file` names it in errors.
pub fn read_agc_effect(file: &str, bytes: &[u8]) -> Result<AgcEffect, Error> {
    formats::agc::read_effect(file, bytes)
}

/// Finds the PS5 programs an executable or archive holds. `file` names it in errors.
pub fn find_agc_programs(file: &str, bytes: &[u8]) -> Result<AgcPrograms, Error> {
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
    let instructions = formats::decode_program(binary)?;
    translate::translate(binary, &instructions)
}

/// What a draw must work out before `compile` can translate a gfx10 program's formatted
/// loads. It needs only the number of user-data words, not their values or any shape.
pub fn fetch_plan(binary: &ShaderBinary) -> Result<FetchPlan, Error> {
    let mut planned = binary.clone();
    // A shape never changes how a later V# is worked out, so any one does. There are fewer
    // loads than dwords.
    planned.registers.buffer_shapes = vec![BufferShape::PLANNING; binary.code.len() / DWORD_BYTES];
    let program = match decode(&planned) {
        Err(error) if planned.second_try() => decode(&planned.lane_view()).map_err(|_| error)?,
        program => program?,
    };
    verify(&program)?;
    Ok(FetchPlan::new(program, binary.generation))
}

/// Checks a program's block shape, definition order and operand types.
pub fn verify(program: &Program) -> Result<(), Error> {
    passes::verify(program)
}

/// Decodes, translates, runs the passes and emits a Vulkan SPIR-V module. A program of any
/// stage that stores to memory is refused: only `compile_dispatch` takes one.
pub fn compile(binary: &ShaderBinary) -> Result<CompiledShader, Error> {
    match compile_once(binary) {
        Err(error) if binary.second_try() => compile_once(&binary.lane_view()).map_err(|_| error),
        other => other,
    }
}

fn compile_once(binary: &ShaderBinary) -> Result<CompiledShader, Error> {
    crate::formats::draw_dump::write(binary);
    let mut ir = decode(binary)?;
    let analysis = passes::run(&mut ir, &binary.registers)?;
    if ir.block.iter().any(model::writes_memory) && !draw_store(binary, &ir) {
        return Err(Error::Dispatch(ERROR_UNCHECKED_STORE.into()));
    }
    emit(binary, ir, analysis)
}

/// Whether this is a gfx7 draw whose pixel program stores texels to an image, or dwords to a
/// buffer. A draw has no dispatch to check the places, but its stores are one pixel per
/// invocation to the image or buffer its descriptor names: the module bounds each texel
/// coordinate, and the draw binds that image (and writes it back) or the buffer's guest
/// memory itself (`docs/waves/M7.md` §20).
fn draw_store(binary: &ShaderBinary, program: &model::Program) -> bool {
    let draw = binary.generation == Generation::Gfx7
        && binary.stage == ShaderStage::Pixel
        && binary.registers.dispatch.is_none();
    let stored = |operation: &model::Operation| {
        matches!(
            operation,
            model::Operation::StoreTexel { .. } | model::Operation::StoreDword { update: None, .. }
        )
    };
    draw && program
        .block
        .iter()
        .all(|operation| stored(operation) || !model::writes_memory(operation))
}

/// Compiles a compute program that may store to memory. Its words can only be had for a
/// dispatch that `DispatchModule::check` accepts.
pub fn compile_dispatch(binary: &ShaderBinary) -> Result<DispatchModule, Error> {
    if binary.stage != ShaderStage::Compute {
        return Err(Error::Dispatch(ERROR_NOT_COMPUTE.into()));
    }
    validate_metadata(binary)?;
    let instructions = formats::decode_program(binary)?;
    if let Some(found) = instructions
        .iter()
        .find(|found| !formats::has_dispatch_rule(found))
    {
        let text = format!(
            "{} at byte 0x{:x}: {ERROR_BUFFER_FORM}",
            found.mnemonic(),
            found.offset
        );
        return Err(Error::Dispatch(text));
    }
    let mut ir = translate::translate(binary, &instructions)?;
    let analysis = passes::run(&mut ir, &binary.registers)?;
    let accesses = model::accesses(&ir, &analysis.discovery.resources, &analysis.live)?;
    let shader = emit(binary, ir, analysis)?;
    let size = binary.registers.workgroup_size;
    let generation = binary.generation;
    let numbers = binary.registers.texel_numbers.clone();
    let shapes = binary.registers.buffer_shapes.clone();
    let module = DispatchModule::new(shader, accesses, size, generation);
    Ok(module
        .with_texel_numbers(numbers)
        .with_buffer_shapes(shapes))
}

fn emit(
    binary: &ShaderBinary,
    ir: Program,
    analysis: passes::Analysis,
) -> Result<CompiledShader, Error> {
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
    // Only gfx10 has waves of 32: there the decoder reads a lane mask as one register.
    let wave = binary.registers.wave_size;
    let wave32 = binary.generation == Generation::Gfx10 && wave == WAVE32_LANES;
    if wave != SLICE_WAVE_SIZE && !wave32 {
        return Err(Error::InvalidMetadata(ERROR_WAVE_SIZE));
    }
    model::check_group(binary.generation, binary.registers.workgroup_size)
}
