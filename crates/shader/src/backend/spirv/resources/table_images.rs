//! Bindless tables of T#s (`ValueKind::TableImage`): each is one array of sampled images, of
//! as many as the renderer binds (every whole T# of the table, then the null image), indexed
//! per lane. The index differs between lanes, so the element and the image loaded from it are
//! `NonUniform` (SPIR-V 1.3 with `SPV_EXT_descriptor_indexing`; Vulkan's
//! `runtimeDescriptorArray` and `shaderSampledImageArrayNonUniformIndexing`).

use rspirv::spirv::{Capability, Decoration, StorageClass};

use super::super::{Emitter, backend_error};
use crate::model::{Error, ImageShape, ValueId};

const EXTENSION: &str = "SPV_EXT_descriptor_indexing";

impl Emitter<'_> {
    /// One array variable per table, held as the table value's id until the value is emitted
    /// (`table_image`). A table that is stored to or used atomically has no rule.
    pub(super) fn declare_tables(&mut self) -> Result<(), Error> {
        let analysis = self.analysis;
        for table in &analysis.discovery.resources.table_images {
            if self.stored(table.value) || self.atomic(table.value) {
                let text = format!("a bindless table's image {} is written", table.value.0);
                return Err(Error::Spirv(text));
            }
            self.builder.extension(EXTENSION);
            self.builder.capability(Capability::RuntimeDescriptorArray);
            self.builder
                .capability(Capability::SampledImageArrayNonUniformIndexing);
            let image_type = self.image_type(table.shape);
            let array = self.builder.type_runtime_array(image_type);
            let pointer = (self.builder).type_pointer(None, StorageClass::UniformConstant, array);
            let variable =
                (self.builder).variable(pointer, None, StorageClass::UniformConstant, None);
            self.bind(variable, table.value, table.descriptor_set, table.binding);
        }
        Ok(())
    }

    /// Value `index`, the table's element `entry`: a pointer to it, as an image variable is.
    pub(in crate::backend::spirv) fn table_image(
        &mut self,
        index: usize,
        entry: ValueId,
        shape: ImageShape,
    ) -> Result<(), Error> {
        let array = self.ids[index]
            .ok_or_else(|| Error::Spirv(format!("bindless table {index} has no variable")))?;
        let image_type = self.image_type(shape);
        let pointer = (self.builder).type_pointer(None, StorageClass::UniformConstant, image_type);
        let entry = self.id(entry)?;
        let element =
            (self.builder.access_chain(pointer, None, array, [entry])).map_err(backend_error)?;
        self.builder.decorate(element, Decoration::NonUniform, []);
        self.ids[index] = Some(element);
        Ok(())
    }

    /// Whether `image` is an element of a bindless table: what is loaded from it, and made of
    /// that, is `NonUniform` too.
    pub(in crate::backend::spirv) fn non_uniform(&mut self, image: ValueId, made: &[u32]) {
        let table = (self.analysis.discovery.resources.table_images.iter())
            .any(|table| table.value == image);
        if table {
            for id in made {
                self.builder.decorate(*id, Decoration::NonUniform, []);
            }
        }
    }
}
