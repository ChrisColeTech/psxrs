use rspirv::spirv::Word;

use super::{Emitter, backend_error};
use crate::model::{Error, Input, ShaderStage, ValueId, ValueKind};

impl Emitter<'_> {
    fn missing(what: &str) -> Error {
        Error::Spirv(format!("{what} was not declared"))
    }

    fn input(&mut self, input: Input) -> Result<Word, Error> {
        match input {
            Input::ThreadId(component) => {
                let variable = self.thread_id.ok_or_else(|| Self::missing("thread id"))?;
                let vector = self
                    .builder
                    .load(self.types.word3, None, variable, None, [])
                    .map_err(backend_error)?;
                self.builder
                    .composite_extract(self.types.word, None, vector, [u32::from(component)])
                    .map_err(backend_error)
            }
            Input::VertexId => {
                let variable = self
                    .vertex_index
                    .ok_or_else(|| Self::missing("vertex index"))?;
                let index = self
                    .builder
                    .load(self.types.int, None, variable, None, [])
                    .map_err(backend_error)?;
                self.builder
                    .bitcast(self.types.word, None, index)
                    .map_err(backend_error)
            }
            Input::Barycentric { .. } => Err(Error::Spirv(
                "a barycentric weight is used outside a v_interp pair; not emitted".into(),
            )),
        }
    }

    fn sample(
        &mut self,
        image: ValueId,
        sampler: ValueId,
        coordinates: [ValueId; 2],
    ) -> Result<Word, Error> {
        if self.binary.stage != ShaderStage::Pixel {
            return Err(Error::Spirv(
                "an implicit-LOD sample outside a pixel shader is not emitted".into(),
            ));
        }
        let (image_variable, sampler_variable) = (self.id(image)?, self.id(sampler)?);
        let float = self.types.float;
        let image_type = self.builder.type_image(
            float,
            rspirv::spirv::Dim::Dim2D,
            0,
            0,
            0,
            1,
            rspirv::spirv::ImageFormat::Unknown,
            None,
        );
        let sampler_type = self.builder.type_sampler();
        let sampled_type = self.builder.type_sampled_image(image_type);
        let image = self
            .builder
            .load(image_type, None, image_variable, None, [])
            .map_err(backend_error)?;
        let sampler = self
            .builder
            .load(sampler_type, None, sampler_variable, None, [])
            .map_err(backend_error)?;
        let combined = self
            .builder
            .sampled_image(sampled_type, None, image, sampler)
            .map_err(backend_error)?;
        let u = self.float(coordinates[0])?;
        let v = self.float(coordinates[1])?;
        let uv = self
            .builder
            .composite_construct(self.types.vec2, None, [u, v])
            .map_err(backend_error)?;
        self.builder
            .image_sample_implicit_lod(self.types.vec4, None, combined, uv, None, [])
            .map_err(backend_error)
    }

    /// One channel of a vector that is either a loaded attribute or a sample result.
    fn channel(&mut self, index: usize, vector: Word, component: u8) -> Result<(), Error> {
        let float = self
            .builder
            .composite_extract(self.types.float, None, vector, [u32::from(component)])
            .map_err(backend_error)?;
        self.set_float(index, float)
    }

    /// Emits every live value in arena order, which is a valid definition order.
    pub(super) fn values(&mut self) -> Result<(), Error> {
        let program = self.program;
        for (index, value) in program.values.iter().enumerate() {
            if !self.is_live(index) {
                continue;
            }
            match &value.kind {
                ValueKind::Constant(constant) => {
                    let id = self.builder.constant_bit32(self.types.word, *constant);
                    self.ids[index] = Some(id);
                }
                ValueKind::Input(input) => self.ids[index] = Some(self.input(*input)?),
                ValueKind::Unary { op, value } => self.unary(index, *op, *value)?,
                ValueKind::Binary { op, left, right } => self.binary(index, *op, *left, *right)?,
                ValueKind::Attribute {
                    index: attribute,
                    channel,
                    ..
                } => {
                    let variable = self
                        .attributes
                        .get(attribute)
                        .copied()
                        .ok_or_else(|| Self::missing("attribute"))?;
                    let vector = self
                        .builder
                        .load(self.types.vec4, None, variable, None, [])
                        .map_err(backend_error)?;
                    self.channel(index, vector, *channel)?;
                }
                ValueKind::Sample {
                    image,
                    sampler,
                    coordinates,
                } => self.ids[index] = Some(self.sample(*image, *sampler, *coordinates)?),
                ValueKind::Extract { vector, component } => {
                    let vector = self.id(*vector)?;
                    self.channel(index, vector, *component)?;
                }
                ValueKind::UserBuffer { .. }
                | ValueKind::UserImage { .. }
                | ValueKind::UserSampler { .. } => {}
                ValueKind::UserData(_) | ValueKind::InterpolationSetup { .. } => {
                    return Err(Error::Spirv(format!(
                        "value {index} ({:?}) is live but has no emission",
                        value.kind
                    )));
                }
            }
        }
        Ok(())
    }
}
