use rspirv::dr::Operand;
use rspirv::spirv::{BuiltIn, Capability, Decoration, StorageClass, Word};

use super::Emitter;
use crate::model::{Error, ExportTarget, Input, Interpolation, Operation, ShaderStage, ValueKind};

impl Emitter<'_> {
    fn variable(&mut self, class: StorageClass, pointee: Word) -> Word {
        let pointer = self.builder.type_pointer(None, class, pointee);
        let variable = self.builder.variable(pointer, None, class, None);
        self.interface.push(variable);
        variable
    }

    fn built_in(&mut self, class: StorageClass, pointee: Word, built_in: BuiltIn) -> Word {
        let variable = self.variable(class, pointee);
        self.builder
            .decorate(variable, Decoration::BuiltIn, [Operand::BuiltIn(built_in)]);
        variable
    }

    fn located(&mut self, class: StorageClass, location: u8) -> Word {
        let variable = self.variable(class, self.types.vec4);
        self.builder.decorate(
            variable,
            Decoration::Location,
            [Operand::LiteralBit32(u32::from(location))],
        );
        variable
    }

    fn attribute(&mut self, index: u8, mode: Interpolation) -> Result<(), Error> {
        if self.attributes.contains_key(&index) {
            return Ok(());
        }
        let variable = self.located(StorageClass::Input, index);
        let decoration = match mode {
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
        self.attributes.insert(index, variable);
        Ok(())
    }

    fn output(&mut self, target: ExportTarget) -> Result<(), Error> {
        if self.outputs.contains_key(&target) {
            return Ok(());
        }
        let stage = self.binary.stage;
        let variable = match (stage, target) {
            (ShaderStage::Pixel, ExportTarget::RenderTarget(index)) => {
                self.located(StorageClass::Output, index)
            }
            (ShaderStage::Vertex, ExportTarget::Parameter(index)) => {
                self.located(StorageClass::Output, index)
            }
            (ShaderStage::Vertex, ExportTarget::Position(0)) => {
                self.built_in(StorageClass::Output, self.types.vec4, BuiltIn::Position)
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
                ValueKind::Input(Input::ThreadId(_)) if self.thread_id.is_none() => {
                    let variable = self.built_in(
                        StorageClass::Input,
                        self.types.word3,
                        BuiltIn::LocalInvocationId,
                    );
                    self.thread_id = Some(variable);
                }
                ValueKind::Input(Input::VertexId) if self.vertex_index.is_none() => {
                    let variable =
                        self.built_in(StorageClass::Input, self.types.int, BuiltIn::VertexIndex);
                    self.vertex_index = Some(variable);
                }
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
