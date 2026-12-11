//! One segment (`plan.rs`): its instructions, then its exit. A branch's condition is the
//! wave's (`SCC`, `VCCZ`, `EXECZ`), so every invocation of a wave takes the same exit.

use rspirv::spirv::{Op, SelectionControl, Word};

use super::Emitter;
use super::core::spirv_error;
use super::skeleton::{END, WAIT, YIELD};
use crate::model::{Class, Error, Operand};
use crate::wave::plan::{Body, Exit, Segment};

impl Emitter<'_> {
    pub(super) fn segment(&mut self, segment: &Segment) -> Result<(), Error> {
        self.forget_active();
        let written = self.segment_checked(segment);
        self.forget_active();
        written
    }

    fn segment_checked(&mut self, segment: &Segment) -> Result<(), Error> {
        if !segment.check_dirty {
            return self.segment_body(segment);
        }
        let dirty = self.load(self.var.dirty)?;
        let dirty = self.nonzero(dirty)?;
        let [wait, run, merge] = [(); 3].map(|()| self.b.id());
        let b = &mut self.b;
        b.selection_merge(merge, SelectionControl::NONE)
            .map_err(spirv_error)?;
        b.branch_conditional(dirty, wait, run, [])
            .map_err(spirv_error)?;
        b.begin_block(Some(wait)).map_err(spirv_error)?;
        let yielded = self.u(YIELD);
        self.store(self.var.state, yielded)?;
        self.b.branch(merge).map_err(spirv_error)?;
        self.b.begin_block(Some(run)).map_err(spirv_error)?;
        self.segment_body(segment)?;
        self.b.branch(merge).map_err(spirv_error)?;
        self.b.begin_block(Some(merge)).map_err(spirv_error)?;
        Ok(())
    }

    fn segment_body(&mut self, segment: &Segment) -> Result<(), Error> {
        match &segment.body {
            Body::Code(range) => {
                for index in range.clone() {
                    self.at = index;
                    let name = self.name();
                    let handled_by_exit = Self::is_exit(self.instruction().class, name);
                    if !handled_by_exit {
                        self.emit_instruction()?;
                    }
                }
            }
            Body::Pull(index) => {
                self.at = *index;
                self.pull()?;
            }
        }
        self.exit(&segment.exit)
    }

    fn is_exit(class: Class, name: &str) -> bool {
        class == Class::Sopp
            && (name.starts_with("s_cbranch_scc")
                || name.starts_with("s_cbranch_vcc")
                || name.starts_with("s_cbranch_exec")
                || ["s_branch", "s_endpgm", "s_barrier"].contains(&name))
    }

    fn goto(&mut self, segment: u32) -> Result<(), Error> {
        let pc = self.u(segment);
        self.store(self.var.pc, pc)
    }

    fn exit(&mut self, exit: &Exit) -> Result<(), Error> {
        match exit {
            Exit::Goto(segment) => self.goto(*segment),
            Exit::Branch {
                at,
                taken,
                otherwise,
            } => {
                self.at = *at;
                let condition = self.branch_condition()?;
                let (taken, otherwise) = (self.u(*taken), self.u(*otherwise));
                let pc = self.select(condition, taken, otherwise)?;
                self.store(self.var.pc, pc)
            }
            Exit::Yield(segment) => {
                self.goto(*segment)?;
                let state = self.u(YIELD);
                self.store(self.var.state, state)
            }
            Exit::Wait(segment) => {
                self.goto(*segment)?;
                let barriers = self.load(self.var.barriers)?;
                let one = self.u(1);
                let barriers = self.uop(Op::IAdd, barriers, one)?;
                self.store(self.var.barriers, barriers)?;
                let state = self.u(WAIT);
                self.store(self.var.state, state)
            }
            Exit::End => {
                let state = self.u(END);
                self.store(self.var.state, state)
            }
        }
    }

    fn branch_condition(&mut self) -> Result<Word, Error> {
        let name = self.name().to_owned();
        let (operand, taken_when_zero) = match name.as_str() {
            "s_cbranch_scc0" => (Operand::Scc, true),
            "s_cbranch_scc1" => (Operand::Scc, false),
            // VCCZ and EXECZ read 1 when the mask is empty.
            "s_cbranch_vccz" => (Operand::Vccz, false),
            "s_cbranch_vccnz" => (Operand::Vccz, true),
            "s_cbranch_execz" => (Operand::Execz, false),
            "s_cbranch_execnz" => (Operand::Execz, true),
            _ => return Err(self.refusal("a branch with no rule")),
        };
        let value = self.read(operand)?;
        let zero = self.u(0);
        let op = if taken_when_zero {
            Op::IEqual
        } else {
            Op::INotEqual
        };
        self.test(op, value, zero)
    }
}
