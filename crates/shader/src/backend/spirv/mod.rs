mod arithmetic;
mod convert;
mod draw;
mod effects;
mod image_queries;
mod images;
mod inputs;
mod interface;
mod logic;
mod loops;
mod resources;
mod unary;
mod values;

use std::collections::HashMap;

use rspirv::binary::Assemble;
use rspirv::dr::Builder;
use rspirv::spirv::{
    AddressingModel, Capability, ExecutionMode, ExecutionModel, FunctionControl, MemoryModel, Word,
};

use crate::constants::{ENTRY_POINT, SPIRV_MAJOR, SPIRV_MINOR};
use crate::model::{Error, ExportTarget, Program, ShaderBinary, ShaderStage, ValueId};
use crate::passes::Analysis;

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
    /// The SPIR-V id of each emitted IR value: a word, a vector, or a resource variable.
    pub ids: Vec<Option<Word>>,
    /// Float views of word values, so a value used as a float twice is cast once.
    pub floats: HashMap<u32, Word>,
    pub interface: Vec<Word>,
    pub thread_id: Option<Word>,
    pub vertex_index: Option<Word>,
    pub attributes: HashMap<u8, Word>,
    pub outputs: HashMap<ExportTarget, Word>,
    pub buffer_types: Option<(Word, Word)>,
    /// The uniform block of draw words, when the program reads any.
    pub words: Option<Word>,
    pub fragment_position: Option<Word>,
    pub instance_index: Option<Word>,
    /// Vertex input variables by location.
    pub vertex_inputs: HashMap<u8, Word>,
    /// The `GLSL.std.450` instruction set, imported on first use.
    pub glsl: Option<Word>,
    /// The function-local variable of each live loop variable, by its value's index.
    pub carried: HashMap<u32, Word>,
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

    /// The value as an `OpTypeFloat 32`.
    pub fn float(&mut self, value: ValueId) -> Result<Word, Error> {
        if let Some(id) = self.floats.get(&value.0) {
            return Ok(*id);
        }
        let word = self.id(value)?;
        let float = self
            .builder
            .bitcast(self.types.float, None, word)
            .map_err(backend_error)?;
        self.floats.insert(value.0, float);
        Ok(float)
    }

    /// Records a float result for value `index` and its word view.
    pub fn set_float(&mut self, index: usize, float: Word) -> Result<(), Error> {
        let word = self
            .builder
            .bitcast(self.types.word, None, float)
            .map_err(backend_error)?;
        self.floats.insert(index as u32, float);
        self.ids[index] = Some(word);
        Ok(())
    }

    /// The lane-bit type, declared when a program first needs it.
    pub fn boolean(&mut self) -> Word {
        self.builder.type_bool()
    }

    pub fn is_live(&self, index: usize) -> bool {
        self.analysis.live.get(index).copied().unwrap_or(false)
    }
}

/// Emits one Vulkan SPIR-V module with a `main` entry point for the binary's stage.
pub(crate) fn emit(
    binary: &ShaderBinary,
    program: &Program,
    analysis: &Analysis,
) -> Result<Vec<u32>, Error> {
    let mut builder = Builder::new();
    builder.set_version(SPIRV_MAJOR, SPIRV_MINOR);
    builder.capability(Capability::Shader);
    builder.memory_model(AddressingModel::Logical, MemoryModel::GLSL450);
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
    let mut emitter = Emitter {
        builder,
        types,
        program,
        analysis,
        binary,
        ids: vec![None; program.values.len()],
        floats: HashMap::new(),
        interface: Vec::new(),
        thread_id: None,
        vertex_index: None,
        attributes: HashMap::new(),
        outputs: HashMap::new(),
        buffer_types: None,
        words: None,
        fragment_position: None,
        instance_index: None,
        vertex_inputs: HashMap::new(),
        glsl: None,
        carried: HashMap::new(),
    };
    emitter.declare_resources()?;
    emitter.declare_words()?;
    emitter.declare_vertex_inputs();
    emitter.declare_interface()?;
    let void = emitter.types.void;
    let function_type = emitter.builder.type_function(void, Vec::<Word>::new());
    let function = emitter
        .builder
        .begin_function(void, None, FunctionControl::NONE, function_type)
        .map_err(backend_error)?;
    emitter.builder.begin_block(None).map_err(backend_error)?;
    emitter.declare_carried()?;
    emitter.region(0..program.values.len(), 0..program.block.len())?;
    emitter.builder.end_function().map_err(backend_error)?;
    let model = match binary.stage {
        ShaderStage::Vertex => ExecutionModel::Vertex,
        ShaderStage::Pixel => ExecutionModel::Fragment,
        ShaderStage::Compute => ExecutionModel::GLCompute,
    };
    let interface = std::mem::take(&mut emitter.interface);
    emitter
        .builder
        .entry_point(model, function, ENTRY_POINT, interface);
    match binary.stage {
        ShaderStage::Compute => emitter.builder.execution_mode(
            function,
            ExecutionMode::LocalSize,
            binary.registers.workgroup_size,
        ),
        ShaderStage::Pixel => {
            emitter
                .builder
                .execution_mode(function, ExecutionMode::OriginUpperLeft, []);
            if emitter.outputs.contains_key(&ExportTarget::Depth) {
                emitter
                    .builder
                    .execution_mode(function, ExecutionMode::DepthReplacing, []);
            }
        }
        ShaderStage::Vertex => {}
    }
    Ok(emitter.builder.module().assemble())
}
