//! Reads a module performs only where their lane runs (`Program::guarded`). The console's
//! wave branches over a block no lane of it is in, so a pixel pays nothing for a light it is
//! outside of; a module that read everywhere and kept the lane's results paid for every one
//! (First Light's tiled lights, `docs/waves/M7.md` §26). Elsewhere the read gives 0, which a
//! register write under the same lane bit never keeps.

use rspirv::spirv::{SelectionControl, Word};

use super::super::{Emitter, backend_error};
use crate::model::{Error, ValueId, ValueKind};

impl Emitter<'_> {
    /// The lane bit the read at `index` runs under, unless it folded to true. `guarded` is in
    /// arena order: the translator records each read as it adds it.
    fn lane_of(&self, index: usize) -> Option<ValueId> {
        let guarded = &self.program.guarded;
        let at = guarded.binary_search_by_key(&index, |(read, _)| read.0 as usize);
        let lane = guarded.get(at.ok()?)?.1;
        let folded = self.program.value(lane).ok().map(|value| &value.kind);
        (folded != Some(&ValueKind::Flag(true))).then_some(lane)
    }

    /// The read at `index`, of type `ty`, emitted by `read` in a block entered only where its
    /// lane runs; 0 elsewhere.
    pub(super) fn guarded(
        &mut self,
        index: usize,
        ty: Word,
        read: impl FnOnce(&mut Self) -> Result<Word, Error>,
    ) -> Result<Word, Error> {
        let Some(lane) = self.lane_of(index) else {
            return read(self);
        };
        let condition = self.id(lane)?;
        let zero = self.builder.constant_null(ty);
        let before = self.current_label()?;
        let (then, merge) = (self.builder.id(), self.builder.id());
        (self.builder.selection_merge(merge, SelectionControl::NONE)).map_err(backend_error)?;
        (self.builder.branch_conditional(condition, then, merge, [])).map_err(backend_error)?;
        self.builder
            .begin_block(Some(then))
            .map_err(backend_error)?;
        // A float view the read makes of one of its operands is made in this block, which
        // does not dominate what comes after it: only the views made before stay known.
        let outside = self.floats.clone();
        let found = read(self)?;
        self.floats = outside;
        let last = self.current_label()?;
        self.builder.branch(merge).map_err(backend_error)?;
        self.builder
            .begin_block(Some(merge))
            .map_err(backend_error)?;
        let pairs = [(found, last), (zero, before)];
        (self.builder.phi(ty, None, pairs)).map_err(backend_error)
    }
}
