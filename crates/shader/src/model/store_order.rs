//! Where a stored image keeps each of the program's channels. A T# selects, for each channel
//! the program reads, one of the texel's components in memory (or a constant 0 or 1), and a
//! store through that T# puts each channel back where a read would take it from. The device
//! applies the selects for a sampled view; a storage view has none (Vulkan requires the
//! identity mapping), so a module that stores to an image, or reads one through its storage
//! binding, moves the channels itself.
//!
//! First Light's lighting dispatch stores to its `16_16_16_16` float target through a T# that
//! selects blue, green, red, alpha: stored in order, the scene's red and blue changed places.
//!
//! reference-matched: shadPS4 `shader_recompiler/ir/passes/resource_tracking_pass.cpp` (an
//! image write applies the inverse of the T#'s swizzle, a read through a storage image the
//! swizzle), `video_core/amdgpu/swizzle.h` (the inverse: each selected component takes the
//! channel that selects it).

/// For each of the program's four channels, the view's component it is (0 to 3), or
/// `STORE_ZERO` / `STORE_ONE` for a constant select.
pub type StoreOrder = [u8; 4];

pub const STORE_IN_ORDER: StoreOrder = [0, 1, 2, 3];
/// A channel the T# reads as a constant: a store of it goes nowhere.
pub const STORE_ZERO: u8 = 4;
pub const STORE_ONE: u8 = 5;

/// For each of the view's components, the program channel a store writes there: the first
/// that selects it. `None` where no channel does: 0 is stored.
pub fn stored_channels(order: StoreOrder) -> [Option<usize>; 4] {
    core::array::from_fn(|component| order.iter().position(|it| usize::from(*it) == component))
}

/// `order` as the word a wave module reads beside the slot's T# (`PARAM_STORE_ORDER_WORD`):
/// a byte a channel, and 0 for the plain order, so a slot nothing set stores in order.
pub fn store_order_word(order: StoreOrder) -> u32 {
    u32::from_le_bytes(order) ^ u32::from_le_bytes(STORE_IN_ORDER)
}
