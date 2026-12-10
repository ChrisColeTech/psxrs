//! Same-address stores (decision D2): the last active lane in lane order wins. In a half a
//! lane drops its store when a higher active lane of its half stores at the same key; the
//! halves are ordered by a handshake: the low half stores, then counts its stores in the
//! wave's `order` word, and the high half waits for that count before it stores. Both halves
//! run the same instructions (the wave model), so the low half never waits on the high one.

use rspirv::spirv::{LoopControl, MemorySemantics, Op, Scope, Word};

use super::Emitter;
use super::core::spirv_error;
use crate::constants::wave::HALF_LANES;
use crate::model::Error;

impl Emitter<'_> {
    fn ballot(&mut self, condition: Word) -> Result<Word, Error> {
        let (ty, scope) = (self.ty.uvec4, self.u(Scope::Subgroup as u32));
        let ballot = self.b.group_non_uniform_ballot(ty, None, scope, condition);
        let ballot = ballot.map_err(spirv_error)?;
        let word = self.b.composite_extract(self.ty.u32, None, ballot, [0]);
        word.map_err(spirv_error)
    }

    pub(super) fn shuffle(&mut self, value: Word, from: Word) -> Result<Word, Error> {
        let scope = self.u(Scope::Subgroup as u32);
        let shuffled = self
            .b
            .group_non_uniform_shuffle(self.ty.u32, None, scope, value, from);
        shuffled.map_err(spirv_error)
    }

    pub(super) fn workgroup_semantics(&mut self, order: MemorySemantics) -> (Word, Word) {
        let semantics = order | MemorySemantics::WORKGROUP_MEMORY | MemorySemantics::UNIFORM_MEMORY;
        (self.u(Scope::Workgroup as u32), self.u(semantics.bits()))
    }

    /// Runs `store` where `condition` holds and no higher lane of the half stores at `key`
    /// (`span` bytes apart at least, for the quick check), in the order D2 asks for.
    pub fn ordered(
        &mut self,
        key: Word,
        span: u32,
        condition: Word,
        store: impl FnOnce(&mut Self, Word) -> Result<(), Error>,
    ) -> Result<(), Error> {
        let stores = self.load(self.var.stores)?;
        let one = self.u(1);
        let stores = self.uop(Op::IAdd, stores, one)?;
        self.store(self.var.stores, stores)?;
        let order = self.shared_word(self.io.order, self.lane.wave)?;
        let upper = self.lane.upper;
        self.when(upper, |emitter| emitter.wait_for(order, stores))?;
        let keep = self.keeps(key, span, condition)?;
        store(self, keep)?;
        let lower = self.not(upper)?;
        let zero = self.u(0);
        let publisher = self.test(Op::IEqual, self.lane.sub, zero)?;
        let publisher = self.test(Op::LogicalAnd, publisher, lower)?;
        let (scope, semantics) = self.workgroup_semantics(MemorySemantics::RELEASE);
        self.b
            .memory_barrier(scope, semantics)
            .map_err(spirv_error)?;
        self.when(publisher, |emitter| {
            let b = &mut emitter.b;
            b.atomic_store(order, scope, semantics, stores)
                .map_err(spirv_error)
        })
    }

    /// Spins until the wave's `order` word reaches `count`.
    pub(super) fn wait_for(&mut self, order: Word, count: Word) -> Result<(), Error> {
        let [header, body, next, merge] = [(); 4].map(|()| self.b.id());
        self.b.branch(header).map_err(spirv_error)?;
        self.b.begin_block(Some(header)).map_err(spirv_error)?;
        (self.b.loop_merge(merge, next, LoopControl::NONE, [])).map_err(spirv_error)?;
        self.b.branch(body).map_err(spirv_error)?;
        self.b.begin_block(Some(body)).map_err(spirv_error)?;
        let (scope, semantics) = self.workgroup_semantics(MemorySemantics::ACQUIRE);
        let ty = self.ty.u32;
        let seen = self.b.atomic_load(ty, None, order, scope, semantics);
        let seen = seen.map_err(spirv_error)?;
        let done = self.test(Op::UGreaterThanEqual, seen, count)?;
        let b = &mut self.b;
        b.branch_conditional(done, merge, next, [])
            .map_err(spirv_error)?;
        b.begin_block(Some(next)).map_err(spirv_error)?;
        b.branch(header).map_err(spirv_error)?;
        b.begin_block(Some(merge)).map_err(spirv_error)?;
        Ok(())
    }

    /// Whether this lane stores: `condition`, and no higher lane of its half at `key`.
    fn keeps(&mut self, key: Word, span: u32, condition: Word) -> Result<Word, Error> {
        let mask = self.ballot(condition)?;
        let ty = self.ty.u32;
        let (zero, one) = (self.u(0), self.u(1));
        let lowest = self.ext(rspirv::spirv::GLOp::FindILsb, ty, &[mask])?;
        let run = self.uop(Op::ShiftRightLogical, mask, lowest)?;
        let after = self.uop(Op::IAdd, run, one)?;
        let gaps = self.uop(Op::BitwiseAnd, run, after)?;
        let contiguous = self.test(Op::IEqual, gaps, zero)?;
        let first = self.test(Op::IEqual, self.lane.sub, lowest)?;
        let zero_lane = self.test(Op::IEqual, self.lane.sub, zero)?;
        let below = self.uop(Op::ISub, self.lane.sub, one)?;
        // `below` must be a lane of the subgroup even when this lane is inactive and lane 0 is
        // not the lowest active one: `0 - 1` is 0xffffffff, and a shuffle by it is undefined and
        // hangs Metal. Lane 0 reads itself; its value is dropped when it is inactive.
        let below = self.select(zero_lane, self.lane.sub, below)?;
        let previous = self.shuffle(key, below)?;
        let rising = self.test(Op::ULessThan, previous, key)?;
        let gap = self.uop(Op::ISub, key, previous)?;
        let span = self.u(span);
        let apart = self.test(Op::UGreaterThanEqual, gap, span)?;
        let apart = self.test(Op::LogicalAnd, rising, apart)?;
        let fine = self.test(Op::LogicalOr, first, apart)?;
        let idle = self.not(condition)?;
        let fine = self.test(Op::LogicalOr, idle, fine)?;
        let troubled = self.not(fine)?;
        let troubled = self.ballot(troubled)?;
        let calm = self.test(Op::IEqual, troubled, zero)?;
        let quick = self.test(Op::LogicalAnd, contiguous, calm)?;
        self.store(self.var.collides, zero)?;
        let slow = self.not(quick)?;
        self.when(slow, |emitter| emitter.collisions(key, mask))?;
        let collides = self.load(self.var.collides)?;
        let clear = self.test(Op::IEqual, collides, zero)?;
        self.test(Op::LogicalAnd, condition, clear)
    }

    /// Sets `collides` where a higher lane of `mask` has this lane's `key`. Every lane of the
    /// half runs it (the condition is the half's).
    fn collisions(&mut self, key: Word, mask: Word) -> Result<(), Error> {
        let [header, body, next, merge] = [(); 4].map(|()| self.b.id());
        let before = self.label()?;
        let (one, lanes) = (self.u(1), self.u(HALF_LANES));
        self.b.branch(header).map_err(spirv_error)?;
        self.b.begin_block(Some(header)).map_err(spirv_error)?;
        let ty = self.ty.u32;
        let counter = self.b.id();
        let stepped = self.b.id();
        let pairs = [(one, before), (stepped, next)];
        self.b.phi(ty, Some(counter), pairs).map_err(spirv_error)?;
        (self.b.loop_merge(merge, next, LoopControl::NONE, [])).map_err(spirv_error)?;
        let check = self.b.id();
        self.b.branch(check).map_err(spirv_error)?;
        self.b.begin_block(Some(check)).map_err(spirv_error)?;
        let going = self.test(Op::ULessThan, counter, lanes)?;
        self.b
            .branch_conditional(going, body, merge, [])
            .map_err(spirv_error)?;
        self.b.begin_block(Some(body)).map_err(spirv_error)?;
        let other = self.uop(Op::IAdd, self.lane.sub, counter)?;
        let thirty_one = self.u(HALF_LANES - 1);
        let wrapped = self.uop(Op::BitwiseAnd, other, thirty_one)?;
        let theirs = self.shuffle(key, wrapped)?;
        let inside = self.test(Op::ULessThan, other, lanes)?;
        let bit = self.uop(Op::ShiftRightLogical, mask, wrapped)?;
        let bit = self.uop(Op::BitwiseAnd, bit, one)?;
        let active = self.nonzero(bit)?;
        let same = self.test(Op::IEqual, theirs, key)?;
        let hit = self.test(Op::LogicalAnd, inside, active)?;
        let hit = self.test(Op::LogicalAnd, hit, same)?;
        let hit = self.bit_of(hit)?;
        let collides = self.load(self.var.collides)?;
        let collides = self.uop(Op::BitwiseOr, collides, hit)?;
        self.store(self.var.collides, collides)?;
        self.b.branch(next).map_err(spirv_error)?;
        self.b.begin_block(Some(next)).map_err(spirv_error)?;
        let b = &mut self.b;
        b.i_add(ty, Some(stepped), counter, one)
            .map_err(spirv_error)?;
        b.branch(header).map_err(spirv_error)?;
        b.begin_block(Some(merge)).map_err(spirv_error)?;
        Ok(())
    }
}
