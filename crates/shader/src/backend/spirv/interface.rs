use rspirv::dr::Operand;
use rspirv::spirv::{BuiltIn, Capability, Decoration, StorageClass, Word};

use super::Emitter;
use crate::model::{
    ColorFormat, Error, ExportTarget, Input, Interpolation, Operation, ShaderStage, ValueKind,
};

const LAYER_EXTENSION: &str = "SPV_EXT_shader_viewport_index_layer";

impl Emitter<'_> {
    fn variable(&mut self, class: StorageClass, pointee: Word) -> Word {
        let pointer = self.builder.type_pointer(None, class, pointee);
        let variable = self.builder.variable(pointer, None, class, None);
        self.interface.push(variable);
        variable
    }

    pub(super) fn built_in(
        &mut self,
        class: StorageClass,
        pointee: Word,
        built_in: BuiltIn,
    ) -> Word {
        let variable = self.variable(class, pointee);
        self.builder
            .decorate(variable, Decoration::BuiltIn, [Operand::BuiltIn(built_in)]);
        variable
    }

    /// The channel type of a colour output that a program exports integers to: what
    /// `SPI_SHADER_COL_FORMAT` says of the target (a gfx7 draw gives the register's integer
    /// fields only for its integer targets, `gpu` `module_key_pixel.rs`).
    pub(super) fn integer_channel(&self, target: ExportTarget) -> Option<Word> {
        let ExportTarget::RenderTarget(index) = target else {
            return None;
        };
        match ColorFormat::of(self.binary.registers.color_formats, index)? {
            ColorFormat::Uint16 => Some(self.types.word),
            ColorFormat::Sint16 => Some(self.types.int),
            _ => None,
        }
    }

    pub(super) fn located(&mut self, class: StorageClass, location: u8) -> Word {
        self.located_as(class, location, self.types.vec4)
    }

    pub(super) fn located_as(&mut self, class: StorageClass, location: u8, ty: Word) -> Word {
        let variable = self.variable(class, ty);
        self.builder.decorate(
            variable,
            Decoration::Location,
            [Operand::LiteralBit32(u32::from(location))],
        );
        variable
    }

    fn attribute(&mut self, index: u8, mode: Interpolation) -> Result<(), Error> {
        if let Some((_, declared)) = self.attributes.get(&index) {
            if *declared != mode {
                return Err(Error::Spirv(format!(
                    "attribute {index} is read both {declared:?} and {mode:?}"
                )));
            }
            return Ok(());
        }
        if self.vertex_words.contains_key(&index) {
            let text = format!("attribute {index} is read both as 16-bit halves and as a float");
            return Err(Error::Spirv(text));
        }
        let variable = self.located(StorageClass::Input, index);
        let decoration = match mode {
            Interpolation::Flat => Some(Decoration::Flat),
            Interpolation::PerspectiveCenter => None,
            Interpolation::PerspectiveCentroid => Some(Decoration::Centroid),
            Interpolation::PerspectiveSample => Some(Decoration::Sample),
            Interpolation::LinearCenter => Some(Decoration::NoPerspective),
            Interpolation::LinearCentroid | Interpolation::LinearSample => {
                return Err(Error::Spirv(format!(
                    "attribute {index}: {mode:?} interpolation is not emitted"
                )));
            }
        };
        if let Some(decoration) = decoration {
            if decoration == Decoration::Sample {
                self.builder.capability(Capability::SampleRateShading);
            }
            self.builder.decorate(variable, decoration, []);
        }
        self.attributes.insert(index, (variable, mode));
        Ok(())
    }

    fn output(&mut self, target: ExportTarget) -> Result<(), Error> {
        if self.outputs.contains_key(&target) {
            return Ok(());
        }
        let stage = self.binary.stage;
        let dual = self.binary.registers.dual_source;
        let variable = match (stage, target) {
            // reference-matched: shadPS4 `frontend/translate/export.cpp:124-127` (MRT1 is the
            // second source) and `backend/spirv/spirv_emit_context.cpp:754-757` (location 0,
            // index the target's).
            (ShaderStage::Pixel, ExportTarget::RenderTarget(index @ 0..=1)) if dual => {
                let variable = self.located(StorageClass::Output, 0);
                let source = [Operand::LiteralBit32(u32::from(index))];
                self.builder.decorate(variable, Decoration::Index, source);
                variable
            }
            (ShaderStage::Pixel, ExportTarget::RenderTarget(index)) => {
                match self.integer_channel(target) {
                    Some(channel) => {
                        let vector = self.builder.type_vector(channel, 4);
                        self.located_as(StorageClass::Output, index, vector)
                    }
                    None => self.located(StorageClass::Output, index),
                }
            }
            (ShaderStage::Vertex, ExportTarget::Parameter(index)) => {
                self.located(StorageClass::Output, index)
            }
            // The end of the program writes them at the invocation's index (`mesh_tail.rs`).
            (ShaderStage::Mesh, target) => {
                self.declare_input(Input::ThreadId(0));
                self.mesh_output(target)?
            }
            (ShaderStage::Pixel, ExportTarget::Depth) => {
                self.built_in(StorageClass::Output, self.types.float, BuiltIn::FragDepth)
            }
            (ShaderStage::Vertex, ExportTarget::Position(0)) => {
                self.built_in(StorageClass::Output, self.types.vec4, BuiltIn::Position)
            }
            // Vulkan's `shaderOutputLayer`, by its name in SPIR-V before 1.5.
            (ShaderStage::Vertex, ExportTarget::Layer) => {
                self.builder.extension(LAYER_EXTENSION);
                self.builder
                    .capability(Capability::ShaderViewportIndexLayerEXT);
                self.built_in(StorageClass::Output, self.types.word, BuiltIn::Layer)
            }
            _ => {
                return Err(Error::Spirv(format!(
                    "export {target:?} from a {stage:?} shader is not emitted"
                )));
            }
        };
        self.outputs.insert(target, variable);
        Ok(())
    }

    /// Input and output variables for the live stage inputs, attributes and exports.
    pub(super) fn declare_interface(&mut self) -> Result<(), Error> {
        let program = self.program;
        for (index, value) in program.values.iter().enumerate() {
            if !self.is_live(index) {
                continue;
            }
            match value.kind {
                ValueKind::Input(Input::VertexWord { index, .. }) => {
                    self.declare_vertex_word(index)?;
                }
                ValueKind::Input(Input::Barycentric { mode, .. }) => {
                    self.declare_barycentric(mode)?;
                }
                ValueKind::Input(input) => self.declare_input(input),
                ValueKind::Attribute { index, mode, .. } => self.attribute(index, mode)?,
                _ => {}
            }
        }
        for operation in &program.block {
            if let Operation::Export { target, .. } = operation {
                self.output(*target)?;
            }
        }
        Ok(())
    }
}
