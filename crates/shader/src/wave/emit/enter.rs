//! The registers as a dispatch sets them when a wave starts: the user data and the group
//! numbers in SGPRs, the thread numbers in v0..v2, `EXEC` on the lanes that hold one of the
//! group's threads, everything else 0; and the invocation's place in its wave.

use rspirv::spirv::{Op, Word};

use super::Emitter;
use super::core::spirv_error;
use crate::constants::wave::{HALF_LANES, PARAM_USER_WORDS, SGPRS, WAVE_LANES};
use crate::model::Error;

impl Emitter<'_> {
    /// The lane's place, and the registers as a dispatch sets them.
    pub(super) fn enter(&mut self) -> Result<(), Error> {
        let subgroup = self.load(self.io.subgroup)?;
        let sub = self.load(self.io.invocation)?;
        let (one, five) = (self.u(1), self.u(5));
        let wave = self.uop(Op::ShiftRightLogical, subgroup, one)?;
        let half = self.uop(Op::BitwiseAnd, subgroup, one)?;
        let base = self.uop(Op::ShiftLeftLogical, half, five)?;
        let lane = self.uop(Op::IAdd, base, sub)?;
        let bit = self.uop(Op::ShiftLeftLogical, one, sub)?;
        let upper = self.nonzero(half)?;
        self.lane = super::Lane {
            wave,
            sub,
            lane,
            bit,
            upper,
        };
        let zero = self.u(0);
        let var = &self.var;
        let cleared = [var.vcc[0], var.vcc[1], var.m0, var.scc, var.pc, var.state];
        let cleared: Vec<Word> = cleared
            .into_iter()
            .chain([var.step, var.barriers, var.dirty, var.stores])
            .collect();
        // The SGPRs are workgroup memory, which starts with what an earlier group left.
        let cleared = cleared.into_iter().chain(self.var.sgpr.clone());
        for variable in cleared.collect::<Vec<_>>() {
            self.store(variable, zero)?;
        }
        for sgpr in 0..self.entry.user_sgprs.min(PARAM_USER_WORDS) {
            let at = self.u(sgpr);
            let pointer = self.storage_word(self.io.params, at)?;
            let word = self.load(pointer)?;
            self.store(self.var.sgpr[sgpr as usize], word)?;
        }
        let mut next = self.entry.first_group_sgpr() as usize;
        for axis in 0..3 {
            if !self.entry.group_ids[axis] {
                continue;
            }
            let (ty, vector) = (self.ty.u32, self.ty.uvec3);
            let group =
                (self.b.load(vector, None, self.io.group, None, [])).map_err(spirv_error)?;
            let id =
                (self.b.composite_extract(ty, None, group, [axis as u32])).map_err(spirv_error)?;
            let variable = *self
                .var
                .sgpr
                .get(next)
                .ok_or_else(|| self.refusal("SGPRs"))?;
            self.store(variable, id)?;
            next += 1;
        }
        self.enter_threads(wave, lane)?;
        // The wave's count of its low half's stores (`order.rs`, `atomic_wave.rs`) is
        // workgroup memory too: an earlier group's count would let the high half run ahead.
        // The barrier keeps a half from reading it before its wave's lane 0 has cleared it.
        let first = self.test(Op::IEqual, lane, zero)?;
        let order = self.shared_word(self.io.order, wave)?;
        self.when(first, |emitter| emitter.store(order, zero))?;
        self.barrier()
    }

    fn enter_threads(&mut self, wave: Word, lane: Word) -> Result<(), Error> {
        let [x, y, _] = self.entry.group;
        let lanes = self.u(WAVE_LANES);
        let first = self.uop(Op::IMul, wave, lanes)?;
        let flat = self.uop(Op::IAdd, first, lane)?;
        let (width, plane, height) = (self.u(x), self.u(x * y), self.u(y));
        let tx = self.uop(Op::UMod, flat, width)?;
        let row = self.uop(Op::UDiv, flat, width)?;
        let ty = self.uop(Op::UMod, row, height)?;
        let tz = self.uop(Op::UDiv, flat, plane)?;
        for (index, value) in [tx, ty, tz].into_iter().enumerate() {
            if (index as u32) < self.entry.thread_ids
                && let Some(variable) = self.var.vgpr.get(index).copied()
            {
                self.store(variable, value)?;
            }
        }
        let threads = self.u(self.entry.threads());
        let left = self.uop(Op::ISub, threads, first)?;
        let half = self.u(HALF_LANES);
        let low = self.mask_below(left)?;
        let above = self.uop(Op::ISub, left, half)?;
        let wide = self.test(Op::UGreaterThan, left, half)?;
        let zero = self.u(0);
        let high = self.mask_below(above)?;
        let high = self.select(wide, high, zero)?;
        self.store(self.var.exec[0], low)?;
        self.store(self.var.exec[1], high)
    }

    /// The half's SGPRs as workgroup words (`setup.rs` `sgprs`), when the group has room for
    /// them: each of the half's 32 invocations writes the same value. As Function variables
    /// they were each invocation's own registers, live across the whole superstep loop, and
    /// the device ran the hot kernel at a third of its threads (M7.md §29.3). `EXEC`, `VCC`
    /// and the loop's words stay Function variables: moving them too was slower.
    pub(super) fn half_sgprs(&mut self) -> Result<Option<Vec<Word>>, Error> {
        let Some(sgprs) = self.io.sgprs else {
            return Ok(None);
        };
        let subgroup = self.load(self.io.subgroup)?;
        let count = self.u(SGPRS);
        let first = self.uop(Op::IMul, subgroup, count)?;
        let mut sgpr = Vec::new();
        for number in 0..SGPRS {
            let number = self.u(number);
            let at = self.uop(Op::IAdd, first, number)?;
            sgpr.push(self.shared_word(sgprs, at)?);
        }
        Ok(Some(sgpr))
    }

    /// The low `count` bits set, all 32 from 32 on (`count` as an unsigned word).
    pub fn mask_below(&mut self, count: Word) -> Result<Word, Error> {
        let (one, all, half) = (self.u(1), self.u(u32::MAX), self.u(HALF_LANES));
        let whole = self.test(Op::UGreaterThanEqual, count, half)?;
        let shift = self.select(whole, one, count)?;
        let shifted = self.uop(Op::ShiftLeftLogical, one, shift)?;
        let some = self.uop(Op::ISub, shifted, one)?;
        self.select(whole, all, some)
    }
}
