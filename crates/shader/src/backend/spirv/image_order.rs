//! A stored image's channels moved to and from where its view keeps them
//! (`model/store_order.rs`, `ShaderRegisters::store_orders` by binding): a store writes each
//! of the view's components from the channel that selects it, and a read through the storage
//! binding gives each channel the component (or the constant) it selects.

use rspirv::spirv::Word;

use super::super::{Emitter, backend_error};
use crate::model::store_order::{STORE_IN_ORDER, STORE_ONE, StoreOrder, stored_channels};
use crate::model::{Error, TexelNumber, ValueId};

impl Emitter<'_> {
    /// Where the stored image `image`'s view keeps the program's channels: in order unless
    /// the dispatch listed its binding.
    fn store_order(&self, image: ValueId) -> StoreOrder {
        let plan = &self.analysis.discovery.resources;
        let images = plan.images.iter().map(|it| (it.value, it.binding));
        let mut bindings = images.chain(plan.built_images.iter().map(|it| (it.value, it.binding)));
        let Some((_, binding)) = bindings.find(|(value, _)| *value == image) else {
            return STORE_IN_ORDER;
        };
        let orders = &self.binary.registers.store_orders;
        let found = orders.iter().find(|(at, _)| *at == binding);
        found.map_or(STORE_IN_ORDER, |(_, order)| *order)
    }

    /// 0 or 1 as a texel component of `image`.
    fn texel_constant(&mut self, image: ValueId, one: bool) -> Word {
        let component = self.texel_component(image);
        let bits = match (one, self.texel_number(image)) {
            (false, _) => 0,
            (true, TexelNumber::Float) => 1f32.to_bits(),
            (true, _) => 1,
        };
        self.builder.constant_bit32(component, bits)
    }

    /// The program's four `channels` as the components `image`'s view stores.
    pub(in crate::backend::spirv) fn in_store_order(
        &mut self,
        image: ValueId,
        channels: Vec<Word>,
    ) -> Vec<Word> {
        let order = self.store_order(image);
        if order == STORE_IN_ORDER || channels.len() != order.len() {
            return channels;
        }
        let zero = self.texel_constant(image, false);
        let stored = stored_channels(order);
        let pick = |from: Option<usize>| from.map_or(zero, |channel| channels[channel]);
        stored.into_iter().map(pick).collect()
    }

    /// A `texel` read through `image`'s storage binding (a vector of four of its components)
    /// as the program's channels.
    pub(in crate::backend::spirv) fn out_of_store_order(
        &mut self,
        image: ValueId,
        texel: Word,
    ) -> Result<Word, Error> {
        let order = self.store_order(image);
        if order == STORE_IN_ORDER {
            return Ok(texel);
        }
        let component = self.texel_component(image);
        let mut channels = Vec::with_capacity(order.len());
        for select in order {
            let channel = match select {
                0..=3 => {
                    let index = [u32::from(select)];
                    let builder = &mut self.builder;
                    (builder.composite_extract(component, None, texel, index))
                        .map_err(backend_error)?
                }
                other => self.texel_constant(image, other == STORE_ONE),
            };
            channels.push(channel);
        }
        let vector = self.builder.type_vector(component, 4);
        (self.builder.composite_construct(vector, None, channels)).map_err(backend_error)
    }
}
