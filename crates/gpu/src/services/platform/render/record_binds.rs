//! What the open pass's draws bound (REC-FL change 2): a draw binds only what differs from
//! the draw before it in the pass, the recorder's calls and MoltenVK's commands fewer. Held
//! by the open pass (`pass.rs`), so a new pass binds everything again. Within one pass only
//! draws and clears are recorded, and every draw pipeline has the same dynamic states, the
//! scissor and the blend constants (`pipeline.rs`), so binding a pipeline leaves them as set.
//! A draw's sets are its own and are always bound.

use ash::vk;

#[derive(Default)]
pub(super) struct Binds {
    pipeline: vk::Pipeline,
    scissor: Option<vk::Rect2D>,
    blend: Option<[u32; 4]>,
    vertex: Vec<(vk::Buffer, u64, u64)>,
    index: Option<(vk::Buffer, u64, vk::IndexType)>,
}

/// Whether `now` differs from what `slot` holds; it holds `now` after.
fn changed<T: PartialEq>(slot: &mut T, now: T) -> bool {
    let changed = *slot != now;
    if changed {
        *slot = now;
    }
    changed
}

impl Binds {
    pub fn pipeline(&mut self, pipeline: vk::Pipeline) -> bool {
        changed(&mut self.pipeline, pipeline)
    }

    pub fn scissor(&mut self, rect: vk::Rect2D) -> bool {
        changed(&mut self.scissor, Some(rect))
    }

    /// Compared by their bits: the same NaN is equal, and -0 is not 0.
    pub fn blend(&mut self, constants: &[f32; 4]) -> bool {
        changed(&mut self.blend, Some(constants.map(f32::to_bits)))
    }

    pub fn vertex(&mut self, buffers: &[vk::Buffer], offsets: &[u64], sizes: &[u64]) -> bool {
        let same = self.vertex.len() == buffers.len()
            && (self
                .vertex
                .iter()
                .zip(buffers.iter().zip(offsets.iter().zip(sizes))))
            .all(|(held, (buffer, (offset, size)))| *held == (*buffer, *offset, *size));
        if !same {
            let zipped = buffers.iter().zip(offsets.iter().zip(sizes));
            self.vertex = zipped.map(|(b, (o, s))| (*b, *o, *s)).collect();
        }
        !same
    }

    pub fn index(&mut self, buffer: vk::Buffer, offset: u64, width: vk::IndexType) -> bool {
        changed(&mut self.index, Some((buffer, offset, width)))
    }
}

#[cfg(test)]
#[path = "tests/record_binds.rs"]
mod tests;
