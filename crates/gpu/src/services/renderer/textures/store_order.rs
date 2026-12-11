//! Where a dispatch's stored image keeps the program's channels (`shader::store_order`): the
//! channel selects a sampled view of the same T# over the same image would be made with. A
//! storage view takes no selects, so the module moves the channels by this order instead.
//! Over a render target the selects are the target view's (`target_view`: a blue-first
//! device format already holds a swapped target's bytes in the console's order); over any
//! other image they are the T#'s own.

use ash::vk;
use shader::store_order::{STORE_ONE, STORE_ZERO, StoreOrder};

use super::super::{RGBA, channels};
use super::target_view;
use crate::model::Error;
use crate::model::descriptors::Texture;

/// The order of `texture` stored to a render target of format `target`, or to an image of its
/// own format when it is over none.
pub(crate) fn store_order(
    texture: &Texture,
    target: Option<vk::Format>,
) -> Result<StoreOrder, Error> {
    use vk::ComponentSwizzle as C;
    let selects = match target {
        Some(format) => target_view(texture, format)?.1,
        None => channels(texture, RGBA)?,
    };
    let component = |select: C, own: u8| match select {
        C::R => 0,
        C::G => 1,
        C::B => 2,
        C::A => 3,
        C::ZERO => STORE_ZERO,
        C::ONE => STORE_ONE,
        _ => own,
    };
    Ok([
        component(selects.r, 0),
        component(selects.g, 1),
        component(selects.b, 2),
        component(selects.a, 3),
    ])
}

#[cfg(test)]
#[path = "../tests/store_order.rs"]
mod tests;
