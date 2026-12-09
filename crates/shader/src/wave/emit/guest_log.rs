//! The written-page log (`constants::wave` `STATUS_LOGGED`..): a store or atomic that writes
//! guest memory logs its 16 KiB page, unless the set of pages already logged holds it, so the
//! host can tell the write watch what the device wrote (the device's writes don't fault, as
//! the CPU's do).

use rspirv::spirv::{Op, Scope, Word};

use super::Emitter;
use super::guest::Address;
use crate::constants::wave::{
    LOG_PAGES, PAGE_SHIFT, SEEN_WORDS, STATUS_LOG, STATUS_LOGGED, STATUS_SEEN,
};
use crate::model::Error;

impl Emitter<'_> {
    /// Logs the page of `address`, which this lane writes.
    pub(super) fn log_written(&mut self, (low, high): Address) -> Result<(), Error> {
        let (shift, up) = (self.u(PAGE_SHIFT), self.u(32 - PAGE_SHIFT));
        let page = self.uop(Op::ShiftRightLogical, low, shift)?;
        let upper = self.uop(Op::ShiftLeftLogical, high, up)?;
        let page = self.uop(Op::BitwiseOr, page, upper)?;
        let one = self.u(1);
        let tag = self.uop(Op::IAdd, page, one)?;
        let (mask, first) = (self.u(SEEN_WORDS - 1), self.u(STATUS_SEEN));
        let slot = self.uop(Op::BitwiseAnd, page, mask)?;
        let slot = self.uop(Op::IAdd, slot, first)?;
        let seen = self.storage_word(self.io.status, slot)?;
        let (device, relaxed) = (self.u(Scope::Device as u32), self.u(0));
        let ty = self.ty.u32;
        let held = self.op(Op::AtomicLoad, ty, &[seen, device, relaxed])?;
        let new = self.test(Op::INotEqual, held, tag)?;
        self.when(new, |emitter| {
            let before = emitter.atomic(Op::AtomicExchange, seen, tag, None)?;
            let new = emitter.test(Op::INotEqual, before, tag)?;
            emitter.when(new, |emitter| emitter.append_page(page))
        })
    }

    /// Takes the log's next place and writes `page` there, when there is one.
    fn append_page(&mut self, page: Word) -> Result<(), Error> {
        let logged = self.u(STATUS_LOGGED);
        let logged = self.storage_word(self.io.status, logged)?;
        let one = self.u(1);
        let at = self.atomic(Op::AtomicIAdd, logged, one, None)?;
        let room = self.u(LOG_PAGES);
        let fits = self.test(Op::ULessThan, at, room)?;
        self.when(fits, |emitter| {
            let first = emitter.u(STATUS_LOG);
            let at = emitter.uop(Op::IAdd, at, first)?;
            let place = emitter.storage_word(emitter.io.status, at)?;
            emitter
                .atomic(Op::AtomicExchange, place, page, None)
                .map(|_| ())
        })
    }
}
