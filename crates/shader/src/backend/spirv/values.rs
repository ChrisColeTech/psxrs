use rspirv::spirv::Word;

use super::{Emitter, backend_error};
use crate::model::{Error, ShaderStage, ValueId, ValueKind, ValueType, WordPath};

impl Emitter<'_> {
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

    fn interpolated(&mut self, index: usize, attribute: u8, channel: u8) -> Result<(), Error> {
        let variable = self
            .attributes
            .get(&attribute)
            .copied()
            .ok_or_else(|| Error::Spirv(format!("attribute {attribute} was not declared")))?;
        let vector = self
            .builder
            .load(self.types.vec4, None, variable, None, [])
            .map_err(backend_error)?;
        self.channel(index, vector, channel)
    }

    /// The lane-bit values.
    fn bit(&mut self, value: &crate::model::Value) -> Result<Option<Word>, Error> {
        Ok(Some(match &value.kind {
            ValueKind::Flag(flag) => self.flag(*flag),
            ValueKind::Compare {
                domain,
                mask,
                left,
                right,
            } => self.compare(*domain, *mask, *left, *right)?,
            ValueKind::Logic { op, left, right } => self.logic(*op, *left, *right)?,
            ValueKind::LogicNot { value } => self.logic_not(*value)?,
            ValueKind::Select {
                condition,
                if_true,
                if_false,
            } => {
                let ty = if value.ty == ValueType::Bool {
                    self.boolean()
                } else {
                    self.types.word
                };
                self.select(ty, *condition, *if_true, *if_false)?
            }
            _ => return Ok(None),
        }))
    }

    /// Emits every live value in arena order, which is a valid definition order.
    pub(super) fn values(&mut self) -> Result<(), Error> {
        let program = self.program;
        for (index, value) in program.values.iter().enumerate() {
            if !self.is_live(index) {
                continue;
            }
            if let Some(id) = self.bit(value)? {
                self.ids[index] = Some(id);
                continue;
            }
            match &value.kind {
                ValueKind::Constant(constant) => {
                    let id = self.builder.constant_bit32(self.types.word, *constant);
                    self.ids[index] = Some(id);
                }
                ValueKind::Input(input) => self.input(index, *input)?,
                ValueKind::Unary { op, value } => self.unary(index, *op, *value)?,
                ValueKind::Binary { op, left, right } => self.binary(index, *op, *left, *right)?,
                ValueKind::Ternary { op, operands } => self.ternary(index, *op, *operands)?,
                ValueKind::Attribute {
                    index: attribute,
                    channel,
                    ..
                } => self.interpolated(index, *attribute, *channel)?,
                ValueKind::Sample {
                    image,
                    sampler,
                    coordinates,
                } => self.ids[index] = Some(self.sample(*image, *sampler, *coordinates)?),
                ValueKind::Extract { vector, component } => {
                    let vector = self.id(*vector)?;
                    self.channel(index, vector, *component)?;
                }
                ValueKind::UserData(register) => {
                    let location = WordPath::user_data(*register);
                    self.ids[index] = Some(self.draw_word(&location)?);
                }
                ValueKind::TableWord(location) => {
                    self.ids[index] = Some(self.draw_word(location)?);
                }
                ValueKind::VertexInput { attribute, channel } => {
                    self.vertex_input(index, *attribute, *channel)?;
                }
                ValueKind::BufferWord { buffer, dword } => {
                    self.ids[index] = Some(self.buffer_word(*buffer, *dword)?);
                }
                // Resources were declared as variables before the function.
                ValueKind::Buffer { .. } | ValueKind::Image { .. } | ValueKind::Sampler { .. } => {}
                other => {
                    return Err(Error::Spirv(format!(
                        "value {index} ({other:?}) is live but has no emission"
                    )));
                }
            }
        }
        Ok(())
    }
}
