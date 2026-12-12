#[path = "guarded.rs"]
mod guarded;

use rspirv::spirv::Word;

use super::{Emitter, backend_error};
use crate::constants::{QUAD_LANE_UNUSED, WAVE_QUADS_USED};
use crate::model::{Error, ValueKind, ValueType, WordPath};

impl Emitter<'_> {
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
            .map(|(variable, _)| *variable)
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

    /// Emits the live values of a stretch of the arena in its order, which is a valid
    /// definition order.
    pub(super) fn values(&mut self, range: std::ops::Range<usize>) -> Result<(), Error> {
        let program = self.program;
        for (index, value) in program.values.iter().enumerate().take(range.end) {
            if index < range.start || !self.is_live(index) || self.carried_value(index)? {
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
                ValueKind::Double(op, words, high) => self.double(index, *op, *words, *high)?,
                ValueKind::Attribute {
                    index: attribute,
                    channel,
                    ..
                } => self.interpolated(index, *attribute, *channel)?,
                sample @ ValueKind::Sample { .. } => {
                    let vec4 = self.types.vec4;
                    let read = self.guarded(index, vec4, |emitter| emitter.sample(sample))?;
                    self.ids[index] = Some(read);
                }
                ValueKind::Texel {
                    image,
                    coordinates,
                    lod,
                } => self.ids[index] = Some(self.texel(*image, coordinates, *lod)?),
                ValueKind::ImageInfo {
                    image,
                    lod,
                    component,
                } => self.ids[index] = Some(self.image_info(*image, *lod, *component)?),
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
                    let (word, buffer, dword) = (self.types.word, *buffer, *dword);
                    let read = self.guarded(index, word, |it| it.buffer_word(buffer, dword))?;
                    self.ids[index] = Some(read);
                }
                ValueKind::GuestWord(address) => self.guest_word(index, *address, None)?,
                ValueKind::GuestBufferWord {
                    address,
                    inside,
                    unruled,
                } => self.guest_word(index, *address, Some((*inside, *unruled)))?,
                ValueKind::SharedWord { dword } => self.shared_word(index, *dword)?,
                // The update that finds it defines it.
                ValueKind::UpdateResult => {}
                ValueKind::QuadDifference { value, vertical } => {
                    self.quad_difference(index, *value, *vertical)?;
                }
                ValueKind::QuadLane { .. } => return Err(Error::Spirv(QUAD_LANE_UNUSED.into())),
                ValueKind::WaveQuads { .. } => return Err(Error::Spirv(WAVE_QUADS_USED.into())),
                ValueKind::Shuffle { value, lane } => self.shuffle(index, *value, *lane)?,
                ValueKind::FirstOn(on) => self.first_on(index, *on)?,
                ValueKind::FirstLaneWave(value, on) => {
                    let looped = self.looped(index);
                    self.ids[index] = Some(self.first_lane_wave(*value, *on, looped)?);
                }
                ValueKind::WaveMask(on, half) => {
                    let looped = self.looped(index);
                    self.ids[index] = Some(self.wave_mask(*on, *half, looped)?);
                }
                ValueKind::Subgroup(op, value) => self.subgroup(index, *op, *value)?,
                ValueKind::TableImage {
                    index: entry,
                    shape,
                    ..
                } => self.table_image(index, *entry, *shape)?,
                ValueKind::TableSampler(_, entry) => self.table_sampler(index, *entry)?,
                ValueKind::FetchedWord { load, word } => {
                    self.ids[index] = Some(self.fetched_word(*load, *word)?);
                }
                // Resources were declared as variables before the function.
                ValueKind::Buffer { .. }
                | ValueKind::FetchedBuffer { .. }
                | ValueKind::BuiltBuffer { .. }
                | ValueKind::BuiltSampler { .. }
                | ValueKind::Image { .. }
                | ValueKind::BuiltImage { .. }
                | ValueKind::Sampler { .. } => {}
                // A loop variable was loaded at the top of its loop's body.
                ValueKind::Carried => {}
                other => {
                    return Err(Error::Spirv(format!(
                        "value {index} ({other:?}) is live but has no emission"
                    )));
                }
            }
        }
        self.store_carried(false) // a cut's first half (`group_memory.rs`)
    }
}
