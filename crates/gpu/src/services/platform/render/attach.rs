//! Attaching one target to the draw about to be recorded, after every earlier draw.

use std::collections::HashMap;

use ash::vk;

use super::Target;
use crate::model::Error;

fn missing(address: u64) -> Error {
    Error::Driver(format!("no render target at {address:#x}"))
}

/// Puts the target at `address` in `layout` to be drawn into, after every earlier draw, and
/// returns its view: `level`, the drawn level's when it holds more than one, or its own. It is
/// no longer fresh (never drawn into) afterwards.
/// `buffer` is `None` for a draw that continues the open pass (`pass.rs`): the target is in
/// that layout already and no barrier is recorded.
pub(super) fn attach(
    targets: &mut HashMap<u64, Target>,
    buffer: Option<vk::CommandBuffer>,
    (address, level): (u64, Option<vk::ImageView>),
    usual: vk::ImageLayout,
) -> Result<(vk::ImageView, vk::ImageLayout), Error> {
    let target = targets.get_mut(&address).ok_or_else(|| missing(address))?;
    let layout = target.drawn_layout(usual);
    if let Some(buffer) = buffer {
        target.image.attach(buffer, layout);
    }
    target.fresh = false;
    target.writes += 1;
    Ok((level.unwrap_or_else(|| target.image.view()), layout))
}

/// The view and layout `attach` would give, changing nothing.
pub(super) fn attachment(
    targets: &HashMap<u64, Target>,
    (address, level): (u64, Option<vk::ImageView>),
    usual: vk::ImageLayout,
) -> Result<(vk::ImageView, vk::ImageLayout), Error> {
    let target = targets.get(&address).ok_or_else(|| missing(address))?;
    let layout = target.drawn_layout(usual);
    Ok((level.unwrap_or_else(|| target.image.view()), layout))
}
