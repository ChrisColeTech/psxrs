//! What a draw's targets start with, and what becomes of a target that another replaces.

use super::super::RenderDevice;
use super::super::zeros::{Fill, ZEROS, fill_unwaited};
use crate::model::Error;
use crate::services::flushes::Flush;
use crate::services::renderer::request::{DrawRequest, TargetSpec};

impl RenderDevice {
    /// Takes the target at `address` away before another is made in its place. The draws
    /// recorded so far, which may use it, are sent and not waited for; its image is held
    /// until the device has finished them and its fills, then let go (`let_go_replaced`).
    /// Answers whether there was one.
    pub(super) fn replace(&mut self, address: u64) -> Result<bool, Error> {
        if !self.targets.contains_key(&address) {
            return Ok(false);
        }
        let sent = self.send(Flush::TargetReplaced)?;
        self.let_go_replaced();
        if let Some(mut old) = self.targets.remove(&address) {
            old.pending.extend(sent);
            old.pending.retain(|it| !it.is_done());
            if !old.pending.is_empty() {
                self.held.replaced.push(old);
            }
        }
        Ok(true)
    }

    /// Lets go of the replaced targets the device has finished with.
    pub(in super::super) fn let_go_replaced(&mut self) {
        self.held
            .replaced
            .retain(|it| !it.pending.iter().all(|done| done.is_done()));
    }

    /// How many replaced targets are held for the device.
    #[cfg(test)]
    pub(in super::super) fn replaced_held(&self) -> usize {
        self.held.replaced.len()
    }

    /// The request's targets, each holding what the request says it starts with.
    pub(in super::super) fn ensure_targets(&mut self, request: &DrawRequest) -> Result<(), Error> {
        for color in &request.colors {
            let start = color.start.map(|color| Fill { color, ..ZEROS });
            self.ensure_from(color.target, false, start)?;
        }
        if let Some(spec) = &request.depth {
            let start = request.depth_start.map(|(depth, stencil)| Fill {
                depth,
                stencil,
                ..ZEROS
            });
            self.ensure_from(spec.target, true, start)?;
        }
        Ok(())
    }

    /// `ensure`, and a target that nothing has drawn into yet holds `start`: a colour target's
    /// DCC fast clear before its first draw (`gfx10/dcc_start.rs`), a depth surface's cleared
    /// HTILE and one stencil value (`gfx10/depth_start.rs`); zeros without one. With levels,
    /// `start` is the drawn level's, which the renderer gives only for a level nothing drew
    /// into: only that level is filled, after the draws recorded before.
    pub(in super::super) fn ensure_from(
        &mut self,
        spec: TargetSpec,
        depth: bool,
        start: Option<Fill>,
    ) -> Result<(), Error> {
        self.ensure(spec, depth)?;
        let Some(value) = start else {
            return Ok(());
        };
        let fresh = self.targets.get(&spec.address).is_some_and(|it| it.fresh);
        if !fresh && spec.levels == 1 {
            return Ok(());
        }
        if !fresh {
            self.finish(Flush::TargetCleared)?;
        }
        let Some(target) = self.targets.get_mut(&spec.address) else {
            return Ok(());
        };
        let planes = (target.image.aspect, (spec.level, 1));
        let device = &self.context.device;
        let filled = fill_unwaited(
            &mut self.held.unwaited,
            device,
            &mut target.image,
            value,
            planes,
        )?;
        target.pending.retain(|it| !it.is_done());
        target.pending.push(filled);
        Ok(())
    }
}

#[cfg(test)]
#[path = "tests/target_starts.rs"]
mod tests;
