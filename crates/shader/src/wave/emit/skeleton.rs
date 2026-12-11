//! The module's one function: the wave's registers set up as a dispatch enters (`enter.rs`),
//! then the superstep loop. In each superstep every wave runs its segments (`flow.rs`) while
//! it is running; then every invocation of the group publishes its wave's state, meets the
//! others at one barrier in uniform control flow, and reads every wave's state: a yielded
//! wave runs on, a waiting one runs on once every wave has reached its `s_barrier` or ended,
//! and the loop ends when every wave has ended. Words read across the barrier are written to
//! the half of a workgroup array named by the superstep's parity, so a wave that runs ahead
//! never writes what a slower invocation has yet to read.

use rspirv::dr::Operand;
use rspirv::spirv::{ExecutionMode, ExecutionModel, FunctionControl, LoopControl, Op, Word};
use rspirv::spirv::{MemorySemantics, Scope, SelectionControl, StorageClass};

use super::Emitter;
use super::core::spirv_error;
use crate::constants::wave::{SGPRS, STATE_ENDED, WAVE_LANES};
use crate::model::Error;
use crate::wave::plan::Plan;

/// A wave's state between segments.
pub(super) const RUN: u32 = 0;
pub(super) const YIELD: u32 = 1;
pub(super) const WAIT: u32 = 2;
pub(super) const END: u32 = 3;

impl Emitter<'_> {
    fn function_variable(&mut self) -> Word {
        let (ty, zero) = (self.ty.function_u32, self.u(0));
        self.b
            .variable(ty, None, StorageClass::Function, Some(zero))
    }

    fn declare_registers(&mut self, vgprs: u32) -> Result<(), Error> {
        self.var.vgpr = (0..vgprs).map(|_| self.function_variable()).collect();
        self.var.vcc = [self.function_variable(), self.function_variable()];
        self.var.exec = [self.function_variable(), self.function_variable()];
        self.var.m0 = self.function_variable();
        self.var.scc = self.function_variable();
        self.var.pc = self.function_variable();
        self.var.state = self.function_variable();
        self.var.step = self.function_variable();
        self.var.barriers = self.function_variable();
        self.var.dirty = self.function_variable();
        self.var.stores = self.function_variable();
        self.var.collides = self.function_variable();
        // After every Function variable, as their pointers are made in the block.
        self.var.sgpr = match self.half_sgprs()? {
            Some(sgpr) => sgpr,
            None => (0..SGPRS).map(|_| self.function_variable()).collect(),
        };
        Ok(())
    }

    pub fn barrier(&mut self) -> Result<(), Error> {
        let scope = self.u(Scope::Workgroup as u32);
        let semantics = MemorySemantics::ACQUIRE_RELEASE
            | MemorySemantics::WORKGROUP_MEMORY
            | MemorySemantics::UNIFORM_MEMORY;
        let semantics = self.u(semantics.bits());
        self.b
            .control_barrier(scope, scope, semantics)
            .map_err(spirv_error)
    }

    /// The whole program, `main`.
    pub(super) fn main(&mut self, plan: &Plan, vgprs: u32) -> Result<(), Error> {
        let void = self.ty.void;
        let function = self.b.type_function(void, []);
        let main = (self
            .b
            .begin_function(void, None, FunctionControl::NONE, function))
        .map_err(spirv_error)?;
        self.b.begin_block(None).map_err(spirv_error)?;
        self.declare_registers(vgprs)?;
        self.enter()?;
        let [
            outer,
            outer_merge,
            outer_next,
            inner,
            inner_merge,
            inner_next,
            body,
            cases,
            check,
        ] = [(); 9].map(|()| self.b.id());
        let b = &mut self.b;
        b.branch(outer).map_err(spirv_error)?;
        b.begin_block(Some(outer)).map_err(spirv_error)?;
        (b.loop_merge(outer_merge, outer_next, LoopControl::NONE, [])).map_err(spirv_error)?;
        b.branch(inner).map_err(spirv_error)?;
        b.begin_block(Some(inner)).map_err(spirv_error)?;
        (b.loop_merge(inner_merge, inner_next, LoopControl::NONE, [])).map_err(spirv_error)?;
        b.branch(check).map_err(spirv_error)?;
        b.begin_block(Some(check)).map_err(spirv_error)?;
        let state = self.load(self.var.state)?;
        let run = self.u(RUN);
        let running = self.test(Op::IEqual, state, run)?;
        let b = &mut self.b;
        b.branch_conditional(running, body, inner_merge, [])
            .map_err(spirv_error)?;
        b.begin_block(Some(body)).map_err(spirv_error)?;
        let pc = self.load(self.var.pc)?;
        let labels: Vec<Word> = plan.segments.iter().map(|_| self.b.id()).collect();
        let targets = (0..)
            .zip(&labels)
            .map(|(at, it)| (Operand::LiteralBit32(at), *it));
        let b = &mut self.b;
        b.selection_merge(cases, SelectionControl::NONE)
            .map_err(spirv_error)?;
        b.switch(pc, cases, targets).map_err(spirv_error)?;
        for (segment, label) in plan.segments.iter().zip(labels) {
            self.b.begin_block(Some(label)).map_err(spirv_error)?;
            self.segment(segment)?;
            self.b.branch(cases).map_err(spirv_error)?;
        }
        let b = &mut self.b;
        b.begin_block(Some(cases)).map_err(spirv_error)?;
        b.branch(inner_next).map_err(spirv_error)?;
        b.begin_block(Some(inner_next)).map_err(spirv_error)?;
        b.branch(inner).map_err(spirv_error)?;
        b.begin_block(Some(inner_merge)).map_err(spirv_error)?;
        let ended = self.superstep()?;
        let b = &mut self.b;
        b.branch_conditional(ended, outer_merge, outer_next, [])
            .map_err(spirv_error)?;
        b.begin_block(Some(outer_next)).map_err(spirv_error)?;
        b.branch(outer).map_err(spirv_error)?;
        b.begin_block(Some(outer_merge)).map_err(spirv_error)?;
        b.ret().map_err(spirv_error)?;
        b.end_function().map_err(spirv_error)?;
        let interface = [self.io.subgroup, self.io.invocation, self.io.group];
        self.b
            .entry_point(ExecutionModel::GLCompute, main, "main", interface);
        let size = [self.entry.waves() * WAVE_LANES, 1, 1];
        self.b.execution_mode(main, ExecutionMode::LocalSize, size);
        Ok(())
    }

    /// Publishes the wave's state, meets the group, reads every wave's; answers whether
    /// every wave has ended.
    fn superstep(&mut self) -> Result<Word, Error> {
        let waves = self.entry.waves();
        let step = self.load(self.var.step)?;
        let (one, zero, count) = (self.u(1), self.u(0), self.u(waves));
        let parity = self.uop(Op::BitwiseAnd, step, one)?;
        let first = self.uop(Op::IMul, parity, count)?;
        let state = self.load(self.var.state)?;
        let end = self.u(END);
        let ended = self.test(Op::IEqual, state, end)?;
        let (flag, others) = (self.u(STATE_ENDED), self.u(!STATE_ENDED));
        let flagged = self.select(ended, flag, zero)?;
        let barriers = self.load(self.var.barriers)?;
        let word = self.uop(Op::BitwiseOr, flagged, barriers)?;
        let mine = self.uop(Op::IAdd, first, self.lane.wave)?;
        let publisher = self.test(Op::IEqual, self.lane.lane, zero)?;
        self.when(publisher, |emitter| {
            let pointer = emitter.shared_word(emitter.io.states, mine)?;
            emitter.store(pointer, word)
        })?;
        self.barrier()?;
        let (mut all_ended, mut released) = (self.truth(true), self.truth(true));
        for wave in 0..waves {
            let at = self.u(wave);
            let at = self.uop(Op::IAdd, first, at)?;
            let pointer = self.shared_word(self.io.states, at)?;
            let word = self.load(pointer)?;
            let done = self.uop(Op::BitwiseAnd, word, flag)?;
            let done = self.nonzero(done)?;
            let reached = self.uop(Op::BitwiseAnd, word, others)?;
            let arrived = self.test(Op::UGreaterThanEqual, reached, barriers)?;
            let passes = self.test(Op::LogicalOr, done, arrived)?;
            all_ended = self.test(Op::LogicalAnd, all_ended, done)?;
            released = self.test(Op::LogicalAnd, released, passes)?;
        }
        let (run, wait, yielded) = (self.u(RUN), self.u(WAIT), self.u(YIELD));
        let waiting = self.test(Op::IEqual, state, wait)?;
        let freed = self.test(Op::LogicalAnd, waiting, released)?;
        let resumed = self.test(Op::IEqual, state, yielded)?;
        let runs = self.test(Op::LogicalOr, freed, resumed)?;
        let next = self.select(runs, run, state)?;
        self.store(self.var.state, next)?;
        let step = self.uop(Op::IAdd, step, one)?;
        self.store(self.var.step, step)?;
        self.store(self.var.dirty, zero)?;
        Ok(all_ended)
    }
}
