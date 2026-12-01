//! Ends the threads a dispatch doesn't have, when it ends inside a group.

use rspirv::spirv::{BuiltIn, SelectionControl, StorageClass};

use super::{Emitter, backend_error};
use crate::model::Error;

/// The dispatch's size in threads: x, y and z.
pub(super) const THREAD_LIMIT_WORDS: usize = 3;

impl Emitter<'_> {
    /// Returns before anything else in a thread whose number is past the end of the dispatch
    /// on any axis. The hardware starts no lane for it.
    pub(super) fn end_threads_past_limits(&mut self) -> Result<(), Error> {
        let (Some(first), Some(variable)) = (
            self.analysis.discovery.resources.thread_limits,
            self.global_id,
        ) else {
            return Ok(());
        };
        let (word, boolean) = (self.types.word, self.boolean());
        let thread = self
            .builder
            .load(self.types.word3, None, variable, None, [])
            .map_err(backend_error)?;
        let mut inside = None;
        for axis in (0..).take(THREAD_LIMIT_WORDS) {
            let limit = self.block_word(first + axis)?;
            let number = self
                .builder
                .composite_extract(word, None, thread, [axis])
                .map_err(backend_error)?;
            let below = self
                .builder
                .u_less_than(boolean, None, number, limit)
                .map_err(backend_error)?;
            inside = Some(match inside {
                None => below,
                Some(others) => self
                    .builder
                    .logical_and(boolean, None, others, below)
                    .map_err(backend_error)?,
            });
        }
        let inside = inside.ok_or_else(|| Error::Spirv("a dispatch has no axis".into()))?;
        let (runs, ends) = (self.builder.id(), self.builder.id());
        self.builder
            .selection_merge(runs, SelectionControl::NONE)
            .map_err(backend_error)?;
        self.builder
            .branch_conditional(inside, runs, ends, [])
            .map_err(backend_error)?;
        self.builder
            .begin_block(Some(ends))
            .map_err(backend_error)?;
        self.builder.ret().map_err(backend_error)?;
        self.builder
            .begin_block(Some(runs))
            .map_err(backend_error)?;
        Ok(())
    }

    /// Declares the thread's number in the whole dispatch, when the module compares it.
    pub(super) fn declare_global_id(&mut self) {
        if self.analysis.discovery.resources.thread_limits.is_some() {
            let (class, word3) = (StorageClass::Input, self.types.word3);
            self.global_id = Some(self.built_in(class, word3, BuiltIn::GlobalInvocationId));
        }
    }
}
