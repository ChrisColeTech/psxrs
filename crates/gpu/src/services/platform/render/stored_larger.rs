//! A dispatch that stores to a surface larger than the drawn target at its address. The guest
//! reuses one block of memory for targets of several sizes within a frame (inFAMOUS First
//! Light draws a 1024 x 576 target at the address its lighting dispatch then stores a
//! 1920 x 1080 image to). A store through the larger T# writes a new surface there, as a draw
//! into a target of another shape does (`RenderDevice::ensure`): the smaller target is
//! replaced by one of the T#'s size, all zeros before the dispatch. Kept at its old size, the
//! store would reach only the corner the old target covers, and a later draw sampling the T#
//! would show that corner stretched over the whole picture.

use ash::vk;

use super::super::RenderDevice;
use super::super::targets::Target;
use super::DispatchImage;
use crate::model::Error;
use crate::services::renderer::request::TargetSpec;

/// A target's sides in memory are whole micro tiles (a 1920 x 1080 view of 1920 x 1088).
const TILE: u32 = 8;

/// The shape of the target a dispatch's stores need in place of `held`, when a T# it stores
/// through is wider or taller than it.
fn larger(held: &Target, bindings: &[&DispatchImage]) -> Option<TargetSpec> {
    let spec = held.spec;
    if held.image.aspect != vk::ImageAspectFlags::COLOR || spec.layers > 1 {
        return None;
    }
    let stored = bindings.iter().filter(|it| it.stored);
    let sides = stored
        .filter_map(|it| it.target)
        .map(|it| (it.width, it.height));
    let (width, height) = sides.reduce(|a, b| (a.0.max(b.0), a.1.max(b.1)))?;
    (width > spec.width || height > spec.height).then_some(TargetSpec {
        width: width.next_multiple_of(TILE),
        height: height.next_multiple_of(TILE),
        level: 0,
        layer: 0,
        ..spec
    })
}

impl RenderDevice {
    /// Takes the target at `address` for a dispatch with these bindings, first replaced by a
    /// larger one when the dispatch stores through a larger T# (see the module's notes).
    pub(super) fn take_target_for(
        &mut self,
        address: u64,
        bindings: &[&DispatchImage],
    ) -> Result<Option<Target>, Error> {
        let wanted = self.targets.get(&address);
        if let Some(spec) = wanted.and_then(|held| larger(held, bindings)) {
            self.ensure(spec, false)?;
        }
        Ok(self.targets.remove(&address))
    }
}
