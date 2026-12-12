mod arithmetic;
mod convert;
mod draw;
mod effects;
mod emitter;
mod fetched;
mod group_carry;
mod group_memory;
mod guest;
mod guest_word;
mod image_atomics;
mod image_fetch;
mod image_gather;
mod image_queries;
mod image_stores;
mod image_types;
mod images;
mod inputs;
mod interface;
mod lanes;
mod logic;
mod loops;
mod mesh;
mod mesh_tail;
mod modes;
mod resources;
mod shared;
mod shared_updates;
mod threads;
mod unary;
mod updates;
mod values;
mod vertex_words;
mod wave_first;
mod wave_vote;

use std::collections::HashMap;

use rspirv::binary::Assemble;
use rspirv::dr::Builder;
use rspirv::spirv::{Capability, FunctionControl, MemoryModel, Word};

use crate::constants::{ENTRY_POINT, SPIRV_MAJOR, SPIRV_MINOR};
use crate::model::{Error, ExportTarget, Interpolation, Program, ShaderBinary, ValueId};
use crate::passes::Analysis;
pub(crate) use group_memory::{CutHalf, Half};

pub(super) fn backend_error(error: impl std::fmt::Debug) -> Error {
    Error::Spirv(format!("builder rejected the IR: {error:?}"))
}

pub(super) struct Types {
    pub void: Word,
    /// `OpTypeInt 32 0`: every register word.
    pub word: Word,
    pub int: Word,
    pub float: Word,
    pub vec2: Word,
    pub vec4: Word,
    pub word3: Word,
}

pub(super) struct Emitter<'a> {
    pub builder: Builder,
    pub types: Types,
    pub program: &'a Program,
    pub analysis: &'a Analysis,
    pub binary: &'a ShaderBinary,
    pub live: &'a [bool], // the values emitted: the analysis's, or a half's (`group_memory.rs`)
    pub half: Option<CutHalf<'a>>, // a cut's half (`group_memory.rs`)
    pub group_buffer: Option<[Word; 3]>, // that buffer, the group's first dword, the thread
    pub carried_out: Vec<bool>, // which carried values a first half has stored
    /// The SPIR-V id of each emitted IR value: a word, a vector, or a resource variable.
    pub ids: Vec<Option<Word>>,
    /// Float views of word values, so a value used as a float twice is cast once.
    pub floats: HashMap<u32, Word>,
    pub interface: Vec<Word>,
    pub thread_id: Option<Word>,
    pub group_id: Option<Word>,
    pub global_id: Option<Word>,
    pub vertex_index: Option<Word>,
    /// Each attribute's input and the one mode it is read in.
    pub attributes: HashMap<u8, (Word, Interpolation)>,
    pub outputs: HashMap<ExportTarget, Word>,
    /// A mesh program's outputs, which its staged exports are written to (`mesh.rs`).
    pub mesh_outputs: HashMap<ExportTarget, Vec<Word>>,
    pub buffer_types: Option<(Word, Word)>,
    pub words: Option<Word>, // the uniform block of draw words, when the program reads any
    pub fragment_position: Option<Word>,
    pub instance_index: Option<Word>,
    pub subgroup_lane: Option<Word>, // `SubgroupLocalInvocationId`, when a shuffle reads by it
    pub layer: Option<Word>,         // a fragment's `Layer`, when the ancillary input reads it
    pub front_face: Option<Word>,    // `gl_FrontFacing`, when the program reads the face
    /// The per-vertex arrays by attribute, and the barycentric weights by mode (`vertex_words`).
    pub vertex_words: HashMap<u8, Word>,
    pub barycentrics: HashMap<Interpolation, Word>,
    pub vertex_inputs: HashMap<u8, Word>, // vertex input variables by location
    pub glsl: Option<Word>,               // `GLSL.std.450`, imported on first use
    pub lengths: HashMap<Word, Word>,     // each buffer's length, asked at entry (`draw_lengths`)
    /// The function-local variable of each live loop variable, by its value's index.
    pub carried: HashMap<u32, Word>,
    pub shared: Option<(Word, Word, u32)>, // the group's array, its element pointer and length
    pub gds: Option<Word>, // the Global Data Share's storage buffer (shared_updates.rs)
    pub guest_map: Option<Word>, // the guest map's variable (`guest.rs`)
}

impl Emitter<'_> {
    pub fn id(&self, value: ValueId) -> Result<Word, Error> {
        self.ids
            .get(value.0 as usize)
            .copied()
            .flatten()
            .ok_or_else(|| {
                Error::Spirv(format!("value {} was used before it was emitted", value.0))
            })
    }

    /// The lane-bit type, declared when a program first needs it.
    pub fn boolean(&mut self) -> Word {
        self.builder.type_bool()
    }

    pub fn is_live(&self, index: usize) -> bool {
        self.live.get(index).copied().unwrap_or(false)
    }
}

/// Emits one Vulkan SPIR-V module with a `main` entry point for the binary's stage.
pub(crate) fn emit(
    binary: &ShaderBinary,
    program: &Program,
    analysis: &Analysis,
) -> Result<Vec<u32>, Error> {
    emit_form(binary, (program, analysis), (&analysis.live, None))
}

/// As `emit`, with the values `live` and, for a cut's half, that half, the binding of its
/// group-memory buffer and the values the first carries to the second (`group_memory.rs`).
pub(crate) fn emit_form<'a>(
    binary: &'a ShaderBinary,
    (program, analysis): (&'a Program, &'a Analysis),
    (live, half): (&'a [bool], Option<CutHalf<'a>>),
) -> Result<Vec<u32>, Error> {
    let mut builder = Builder::new();
    builder.set_version(SPIRV_MAJOR, modes::minor_version(binary.stage, SPIRV_MINOR));
    builder.capability(Capability::Shader);
    let addressing = guest::addressing(&analysis.discovery.resources);
    builder.memory_model(addressing, MemoryModel::GLSL450);
    let word = builder.type_int(32, 0);
    let float = builder.type_float(32);
    let types = Types {
        void: builder.type_void(),
        word,
        int: builder.type_int(32, 1),
        float,
        vec2: builder.type_vector(float, 2),
        vec4: builder.type_vector(float, 4),
        word3: builder.type_vector(word, 3),
    };
    let parts = (program, analysis, binary);
    let mut emitter = Emitter::new((builder, types), parts, (live, half));
    emitter.declare_resources()?;
    emitter.declare_guest_map();
    emitter.declare_shared()?;
    emitter.declare_words()?;
    emitter.declare_vertex_inputs();
    emitter.declare_interface()?;
    emitter.declare_global_id();
    let void = emitter.types.void;
    let function_type = emitter.builder.type_function(void, Vec::<Word>::new());
    let function = emitter
        .builder
        .begin_function(void, None, FunctionControl::NONE, function_type)
        .map_err(backend_error)?;
    emitter.builder.begin_block(None).map_err(backend_error)?;
    emitter.declare_carried()?;
    emitter.declare_lengths()?;
    emitter.end_threads_past_limits()?;
    emitter.group_base()?;
    emitter.region(0..program.values.len(), 0..program.block.len())?;
    emitter.builder.end_function().map_err(backend_error)?;
    let model = modes::execution_model(binary.stage);
    let interface = emitter.entry_interface();
    emitter
        .builder
        .entry_point(model, function, ENTRY_POINT, interface);
    emitter.execution_modes(function);
    Ok(emitter.builder.module().assemble())
}
