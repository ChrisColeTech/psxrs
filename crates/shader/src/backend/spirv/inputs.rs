//! The registers the hardware loads at entry, as SPIR-V inputs.

use rspirv::spirv::{BuiltIn, Capability, Decoration, Op, StorageClass, Word};

use super::{Emitter, backend_error};
use crate::constants::{ANCILLARY_LAYER_MASK, ANCILLARY_LAYER_SHIFT};
use crate::model::{Error, Input, ShaderStage};

/// The component of a fragment coordinate that holds 1/w.
const RECIPROCAL_W: u8 = 3;

impl Emitter<'_> {
    fn missing(what: &str) -> Error {
        Error::Spirv(format!("{what} was not declared"))
    }

    /// Declares the variable a live input needs, once.
    pub(super) fn declare_input(&mut self, input: Input) {
        let (word3, int, vec4) = (self.types.word3, self.types.int, self.types.vec4);
        let word = self.types.word;
        let class = StorageClass::Input;
        match input {
            Input::ThreadId(_) | Input::MeshWaveInfo if self.thread_id.is_none() => {
                self.thread_id = Some(self.built_in(class, word3, BuiltIn::LocalInvocationId));
            }
            Input::GroupId(_) if self.group_id.is_none() => {
                self.group_id = Some(self.built_in(class, word3, BuiltIn::WorkgroupId));
            }
            Input::VertexId if self.vertex_index.is_none() => {
                self.vertex_index = Some(self.built_in(class, int, BuiltIn::VertexIndex));
            }
            Input::InstanceId if self.instance_index.is_none() => {
                self.instance_index = Some(self.built_in(class, int, BuiltIn::InstanceIndex));
            }
            Input::FragmentPosition(_) if self.fragment_position.is_none() => {
                self.fragment_position = Some(self.built_in(class, vec4, BuiltIn::FragCoord));
            }
            Input::SubgroupLane if self.subgroup_lane.is_none() => {
                self.builder.capability(Capability::GroupNonUniform);
                let lane = self.built_in(class, word, BuiltIn::SubgroupLocalInvocationId);
                if self.binary.stage == ShaderStage::Pixel {
                    self.builder.decorate(lane, Decoration::Flat, []);
                }
                self.subgroup_lane = Some(lane);
            }
            // rps5e reads the same built-in, with the same capability.
            Input::Ancillary { .. } if self.layer.is_none() => {
                self.builder.capability(Capability::Geometry);
                let layer = self.built_in(class, word, BuiltIn::Layer);
                self.builder.decorate(layer, Decoration::Flat, []);
                self.layer = Some(layer);
            }
            Input::FrontFace if self.front_face.is_none() => {
                let boolean = self.builder.type_bool();
                self.front_face = Some(self.built_in(class, boolean, BuiltIn::FrontFacing));
            }
            _ => {}
        }
    }

    /// One four-float input variable per vertex input location in the plan.
    pub(super) fn declare_vertex_inputs(&mut self) {
        let analysis = self.analysis;
        for input in &analysis.discovery.resources.vertex_inputs {
            let variable = self.located(StorageClass::Input, input.location);
            self.vertex_inputs.insert(input.location, variable);
        }
    }

    /// Emits value `index`, one channel of a vertex attribute.
    pub(super) fn vertex_input(
        &mut self,
        index: usize,
        attribute: u8,
        channel: u8,
    ) -> Result<(), Error> {
        let analysis = self.analysis;
        let planned = analysis
            .discovery
            .resources
            .vertex_inputs
            .iter()
            .find(|input| input.fetch_index == attribute)
            .and_then(|input| self.vertex_inputs.get(&input.location).copied());
        let variable = planned.ok_or_else(|| Self::missing("vertex attribute"))?;
        let float = self.channel_of(variable, channel)?;
        self.set_float(index, float)
    }

    /// A signed built-in as a register word.
    fn index(&mut self, variable: Option<Word>, what: &str) -> Result<Word, Error> {
        let variable = variable.ok_or_else(|| Self::missing(what))?;
        let index = self
            .builder
            .load(self.types.int, None, variable, None, [])
            .map_err(backend_error)?;
        self.instruction(Op::Bitcast, self.types.word, &[index])
    }

    /// One channel of a four-float input variable, as a float.
    fn channel_of(&mut self, variable: Word, channel: u8) -> Result<Word, Error> {
        let vector = self
            .builder
            .load(self.types.vec4, None, variable, None, [])
            .map_err(backend_error)?;
        self.builder
            .composite_extract(self.types.float, None, vector, [u32::from(channel)])
            .map_err(backend_error)
    }

    /// The ancillary word: the layer's 13 bits at bit 16, `class` in bits 0-1.
    fn ancillary(&mut self, class: u8) -> Result<Word, Error> {
        let variable = self.layer.ok_or_else(|| Self::missing("layer"))?;
        let word = self.types.word;
        let layer = self
            .builder
            .load(word, None, variable, None, [])
            .map_err(backend_error)?;
        let mask = self.builder.constant_bit32(word, ANCILLARY_LAYER_MASK);
        let layer = self.instruction(Op::BitwiseAnd, word, &[layer, mask])?;
        let shift = self.builder.constant_bit32(word, ANCILLARY_LAYER_SHIFT);
        let layer = self.instruction(Op::ShiftLeftLogical, word, &[layer, shift])?;
        let class = self.builder.constant_bit32(word, u32::from(class));
        self.instruction(Op::BitwiseOr, word, &[layer, class])
    }

    /// Emits value `index`, an entry register.
    pub(super) fn input(&mut self, index: usize, input: Input) -> Result<(), Error> {
        let word = match input {
            Input::ThreadId(component) | Input::GroupId(component) => {
                let variable = match input {
                    Input::GroupId(_) => self.group_id,
                    _ => self.thread_id,
                };
                let variable = variable.ok_or_else(|| Self::missing("thread or group id"))?;
                let vector = self
                    .builder
                    .load(self.types.word3, None, variable, None, [])
                    .map_err(backend_error)?;
                self.builder
                    .composite_extract(self.types.word, None, vector, [u32::from(component)])
                    .map_err(backend_error)?
            }
            Input::SubgroupLane => {
                let variable = self
                    .subgroup_lane
                    .ok_or_else(|| Self::missing("subgroup lane"))?;
                self.builder
                    .load(self.types.word, None, variable, None, [])
                    .map_err(backend_error)?
            }
            Input::Ancillary { class } => self.ancillary(class)?,
            Input::VertexId => self.index(self.vertex_index, "vertex index")?,
            Input::InstanceId => self.index(self.instance_index, "instance index")?,
            Input::FragmentPosition(component) => {
                let variable = self
                    .fragment_position
                    .ok_or_else(|| Self::missing("fragment position"))?;
                let mut float = self.channel_of(variable, component)?;
                if component == RECIPROCAL_W {
                    // The hardware register holds w; the fragment coordinate holds 1/w.
                    let one = self.float_constant(1.0);
                    float = self.instruction(Op::FDiv, self.types.float, &[one, float])?;
                }
                return self.set_float(index, float);
            }
            Input::Barycentric { mode, component } => {
                return self.barycentric(index, mode, component);
            }
            Input::VertexWord {
                index: attribute,
                channel,
                vertex,
            } => return self.vertex_word(index, (attribute, channel, vertex)),
            Input::MeshWaveInfo => self.mesh_wave_info()?,
            Input::FrontFace => {
                // `gl_FrontFacing` is a bool; the hardware's register word is 1 for a front face.
                let boolean = self.builder.type_bool();
                let variable = self.front_face.ok_or_else(|| Self::missing("the face"))?;
                let facing = self
                    .builder
                    .load(boolean, None, variable, None, [])
                    .map_err(backend_error)?;
                let word = self.types.word;
                let one = self.builder.constant_bit32(word, 1);
                let zero = self.builder.constant_bit32(word, 0);
                self.builder
                    .select(word, None, facing, one, zero)
                    .map_err(backend_error)?
            }
            Input::PrimitiveMask => {
                return Err(Error::Spirv(
                    "the primitive mask is used as a value; not emitted".into(),
                ));
            }
        };
        self.ids[index] = Some(word);
        Ok(())
    }
}
