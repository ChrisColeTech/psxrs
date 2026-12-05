//! What 16-bit interpolation reads (`VK_KHR_fragment_shader_barycentric`): each vertex's word
//! of an attribute, from a `PerVertexKHR` array of three `vec4`s at the attribute's location
//! (the vertex side still writes one `vec4`; per-vertex words aren't interpolated), and the
//! barycentric weights, `BaryCoordKHR` or `BaryCoordNoPerspKHR` components 1 and 2 with the
//! mode's `Centroid` or `Sample`. Vulkan's weights belong to the per-vertex array's order.

use rspirv::spirv::{BuiltIn, Capability, Decoration, StorageClass};

use super::{Emitter, backend_error};
use crate::model::{Error, Interpolation};

const EXTENSION: &str = "SPV_KHR_fragment_shader_barycentric";
const VERTICES: u32 = 3;

impl Emitter<'_> {
    fn barycentric_capability(&mut self) {
        if self.vertex_words.is_empty() && self.barycentrics.is_empty() {
            self.builder.extension(EXTENSION);
            self.builder.capability(Capability::FragmentBarycentricKHR);
        }
    }

    /// The per-vertex array of attribute `index`, once; refused when the attribute is also
    /// read interpolated (`interface.rs`): one location can't be both.
    pub(super) fn declare_vertex_word(&mut self, index: u8) -> Result<(), Error> {
        if self.vertex_words.contains_key(&index) {
            return Ok(());
        }
        if self.attributes.contains_key(&index) {
            let text = format!("attribute {index} is read both as 16-bit halves and as a float");
            return Err(Error::Spirv(text));
        }
        self.barycentric_capability();
        let length = self.builder.constant_bit32(self.types.word, VERTICES);
        let array = self.builder.type_array(self.types.vec4, length);
        let variable = self.located_as(StorageClass::Input, index, array);
        self.builder
            .decorate(variable, Decoration::PerVertexKHR, []);
        self.vertex_words.insert(index, variable);
        Ok(())
    }

    /// The weights of a mode, once.
    pub(super) fn declare_barycentric(&mut self, mode: Interpolation) -> Result<(), Error> {
        if self.barycentrics.contains_key(&mode) {
            return Ok(());
        }
        let (built_in, decoration) = match mode {
            Interpolation::PerspectiveCenter => (BuiltIn::BaryCoordKHR, None),
            Interpolation::PerspectiveCentroid => {
                (BuiltIn::BaryCoordKHR, Some(Decoration::Centroid))
            }
            Interpolation::PerspectiveSample => (BuiltIn::BaryCoordKHR, Some(Decoration::Sample)),
            Interpolation::LinearCenter => (BuiltIn::BaryCoordNoPerspKHR, None),
            Interpolation::LinearCentroid => {
                (BuiltIn::BaryCoordNoPerspKHR, Some(Decoration::Centroid))
            }
            Interpolation::LinearSample => (BuiltIn::BaryCoordNoPerspKHR, Some(Decoration::Sample)),
            Interpolation::Flat => {
                return Err(Error::Spirv("a flat attribute has no weights".into()));
            }
        };
        self.barycentric_capability();
        let vec3 = self.builder.type_vector(self.types.float, VERTICES);
        let variable = self.built_in(StorageClass::Input, vec3, built_in);
        if let Some(decoration) = decoration {
            if decoration == Decoration::Sample {
                self.builder.capability(Capability::SampleRateShading);
            }
            self.builder.decorate(variable, decoration, []);
        }
        self.barycentrics.insert(mode, variable);
        Ok(())
    }

    /// Emits value `index`: channel `channel` of vertex `vertex`'s word, as its bits.
    pub(super) fn vertex_word(
        &mut self,
        index: usize,
        (attribute, channel, vertex): (u8, u8, u8),
    ) -> Result<(), Error> {
        let variable = self.vertex_words.get(&attribute).copied();
        let variable =
            variable.ok_or_else(|| Error::Spirv("vertex words were not declared".into()))?;
        let pointer = self
            .builder
            .type_pointer(None, StorageClass::Input, self.types.vec4);
        let element = self
            .builder
            .constant_bit32(self.types.word, u32::from(vertex));
        let element = self
            .builder
            .access_chain(pointer, None, variable, [element])
            .map_err(backend_error)?;
        let vector = self
            .builder
            .load(self.types.vec4, None, element, None, [])
            .map_err(backend_error)?;
        let float = self
            .builder
            .composite_extract(self.types.float, None, vector, [u32::from(channel)])
            .map_err(backend_error)?;
        self.set_float(index, float)
    }

    /// Emits value `index`: weight `component` (0 is I, 1 is J) of a mode.
    pub(super) fn barycentric(
        &mut self,
        index: usize,
        mode: Interpolation,
        component: u8,
    ) -> Result<(), Error> {
        let variable = self.barycentrics.get(&mode).copied();
        let variable = variable.ok_or_else(|| Error::Spirv("weights were not declared".into()))?;
        let vec3 = self.builder.type_vector(self.types.float, VERTICES);
        let vector = self
            .builder
            .load(vec3, None, variable, None, [])
            .map_err(backend_error)?;
        let weight = [u32::from(component) + 1];
        let float = self
            .builder
            .composite_extract(self.types.float, None, vector, weight)
            .map_err(backend_error)?;
        self.set_float(index, float)
    }
}
