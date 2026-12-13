//! Stage operations in execution order. The ordinary instantiation has no probe state,
//! slot counting, TLS access, clock reads or runtime dispatch in the binding loop.
use std::collections::HashMap;

use super::{DrawObjects, Error, Held, Image, StageRequest, StoredKey, Target};

impl DrawObjects {
    #[inline]
    pub(in crate::services::platform::render) fn fill_stages(
        &mut self,
        stages: [Option<&StageRequest>; 2],
        targets: &HashMap<u64, Target>,
        held: &mut Held,
        stored: &[(StoredKey, &Image)],
    ) -> Result<(), Error> {
        #[cfg(target_os = "macos")]
        if let Some(mut probe) = super::super::recorder_map::probe(stages) {
            for (i, stage) in stages.into_iter().flatten().enumerate() {
                self.stage_set(stage, self.sets[i], targets, held, stored, &mut probe)?;
            }
            return Ok(());
        }
        for (i, stage) in stages.into_iter().flatten().enumerate() {
            self.stage_set(stage, self.sets[i], targets, held, stored, &mut ())?;
        }
        Ok(())
    }
}

#[derive(Clone, Copy, PartialEq)]
pub(in crate::services::platform::render) enum Part {
    Image,
    View,
    TextureOwners,
    Sampler,
    SamplerOwner,
    Update,
    Guest,
}

pub(in crate::services::platform::render) trait Measure {
    fn measure<T>(&mut self, part: Part, operation: impl FnOnce() -> T) -> T;
}

impl Measure for () {
    #[inline(always)]
    fn measure<T>(&mut self, _: Part, operation: impl FnOnce() -> T) -> T {
        operation()
    }
}
