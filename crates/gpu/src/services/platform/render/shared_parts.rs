//! Part copies shared by the draws of one batch (S7d-1, `docs/waves/X9-PREPARE.md`). A part is
//! the top-left of a target copied for a smaller texture (`parts.rs`). Two draws of one batch
//! that sample the same target, at the same size and format, with no draw recorded into that
//! target between them, would copy the same texels; the later one binds the earlier one's copy
//! and records none. A part joins only after its draw was recorded (its copy is in the command
//! buffer, before the later draw), and the map forgets everything when a new batch opens, so
//! no copy is shared across a submission or across a write to its target. The map holds weak
//! handles: it never keeps an image from going back to the pool.

use std::collections::HashMap;
use std::sync::{Arc, Weak};

use ash::vk;

use super::Target;
use super::parts::Part;
use crate::services::platform::resources::Image;

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
struct Key {
    source: u64,
    extent: (u32, u32),
    format: vk::Format,
    /// The planes the copy holds (`COLOR`, or `DEPTH` for a depth target).
    aspect: vk::ImageAspectFlags,
    /// The target's draws recorded when the part was copied (`Target::writes`).
    writes: u64,
}

#[derive(Default)]
pub(super) struct SharedParts(HashMap<Key, Weak<Image>>);

impl SharedParts {
    /// A new batch opens: nothing of an earlier one is shared.
    pub fn clear(&mut self) {
        self.0.clear();
    }

    /// The copy of this part that a draw recorded earlier in the open batch, while its target
    /// is unchanged since then.
    pub fn find(
        &self,
        target: &Target,
        extent: vk::Extent2D,
        format: vk::Format,
        aspect: vk::ImageAspectFlags,
    ) -> Option<Arc<Image>> {
        let key = Key {
            source: target.spec.address,
            extent: (extent.width, extent.height),
            format,
            aspect,
            writes: target.writes,
        };
        self.0.get(&key)?.upgrade()
    }

    /// The parts of a draw that was just recorded, for later draws of the batch.
    pub fn add(&mut self, parts: &[Part]) {
        for part in parts {
            let extent = part.image.extent;
            let key = Key {
                source: part.source,
                extent: (extent.width, extent.height),
                format: part.format,
                aspect: part.aspect,
                writes: part.writes,
            };
            self.0.insert(key, Arc::downgrade(&part.image));
        }
    }
}
