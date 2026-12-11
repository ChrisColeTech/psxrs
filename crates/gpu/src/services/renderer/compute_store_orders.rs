//! Where each image a gfx7 dispatch stores to keeps the program's channels
//! (`textures/store_order.rs`), for the two compute paths: the lane path's module is compiled
//! for the orders that aren't the plain one (`ShaderRegisters::store_orders`), and the wave
//! model's reads its slot's order from the params at run time (`PARAM_STORE_ORDER_WORD`).

use shader::store_order::{STORE_IN_ORDER, StoreOrder, store_order_word};
use shader::{DispatchInputs, DispatchModule, Place};

use super::bound::target_read;
use super::textures::target_views::store_order::store_order;
use crate::model::Error;
use crate::model::descriptors::Texture;
use crate::services::platform::RenderDevice;

/// The format of the render target a store through `texture` goes to, if it goes to one.
fn stored_target(texture: &Texture, device: Option<&RenderDevice>) -> Option<ash::vk::Format> {
    let device = device?;
    let target = device.sampled_target(texture.address)?;
    target_read(texture, true).then(|| device.target_format(target))?
}

/// Each stored image binding of a lane module whose order isn't the plain one, by binding.
/// An atomic's image holds one word a texel and has no order.
pub(crate) fn lane_orders(
    module: &DispatchModule,
    inputs: &DispatchInputs<'_>,
    device: Option<&RenderDevice>,
) -> Result<Vec<(u32, StoreOrder)>, Error> {
    let plan = module.resources();
    let stored = |binding: u32| {
        let found = plan.images.iter().find(|it| it.binding == binding);
        found.is_some_and(|it| it.stored)
    };
    let atomic = |binding: u32| {
        let mut uses = module.accesses().iter().filter(|it| it.binding == binding);
        uses.any(|it| matches!(it.place, Place::Atomic(_)))
    };
    let mut orders = Vec::new();
    for &(binding, words) in &inputs.images {
        if !stored(binding) || atomic(binding) {
            continue;
        }
        let texture = Texture::from_words(words);
        let order = store_order(&texture, stored_target(&texture, device))?;
        if order != STORE_IN_ORDER {
            orders.push((binding, order));
        }
    }
    orders.sort_by_key(|it| it.0);
    Ok(orders)
}

/// The order word of a wave-model slot that stores through `texture`.
pub(crate) fn wave_order_word(
    texture: &Texture,
    device: Option<&RenderDevice>,
) -> Result<u32, Error> {
    let order = store_order(texture, stored_target(texture, device))?;
    Ok(store_order_word(order))
}
