//! Lane-bit values, built with the simplifications that keep predicates readable: a bit known
//! while translating disappears, and the two sides of a branch join back into what they
//! split from.

use super::Translator;
use crate::model::{Error, LogicOp, ValueId, ValueKind, ValueType};

impl Translator<'_> {
    pub(super) fn flag(&mut self, value: bool) -> Result<ValueId, Error> {
        if let Some(id) = self.flags[usize::from(value)] {
            return Ok(id);
        }
        let id = self
            .program
            .add_value(ValueType::Bool, ValueKind::Flag(value))?;
        self.flags[usize::from(value)] = Some(id);
        Ok(id)
    }

    /// The lane bit when it is known while translating.
    pub(super) fn known(&self, id: ValueId) -> Option<bool> {
        match self.program.values.get(id.0 as usize)?.kind {
            ValueKind::Flag(value) => Some(value),
            _ => None,
        }
    }

    fn logic(&mut self, op: LogicOp, left: ValueId, right: ValueId) -> Result<ValueId, Error> {
        self.bit(ValueKind::Logic { op, left, right })
    }

    fn kind(&self, id: ValueId) -> Option<&ValueKind> {
        self.program.values.get(id.0 as usize).map(|v| &v.kind)
    }

    pub(super) fn complementary(&self, left: ValueId, right: ValueId) -> bool {
        let inverts = |a: ValueId, b: ValueId| matches!(self.kind(a), Some(ValueKind::LogicNot { value }) if *value == b);
        inverts(left, right) || inverts(right, left)
    }

    /// The operands of an AND.
    pub(super) fn conjunction(&self, id: ValueId) -> Option<[ValueId; 2]> {
        match self.kind(id)? {
            ValueKind::Logic {
                op: LogicOp::And,
                left,
                right,
            } => Some([*left, *right]),
            _ => None,
        }
    }

    /// Whether `bit` can only be set where `other` is: it is `other`, or an AND one of whose
    /// sides can only be set there. A lane inside a nested block was on in the enclosing one.
    pub(super) fn implies(&self, bit: ValueId, other: ValueId) -> bool {
        bit == other
            || self
                .conjunction(bit)
                .is_some_and(|parts| parts.iter().any(|part| self.implies(*part, other)))
    }

    /// `x OR NOT x` is true (`None`), and `(a AND x) OR (a AND NOT x)` is `a`: what the two
    /// sides of a branch on `x` give when they meet again.
    fn rejoined(&self, left: ValueId, right: ValueId) -> Option<Option<ValueId>> {
        if self.complementary(left, right) {
            return Some(None);
        }
        let (first, second) = (self.conjunction(left)?, self.conjunction(right)?);
        for (shared, other) in [(0, 1), (1, 0)] {
            for (shared_second, other_second) in [(0, 1), (1, 0)] {
                if first[shared] == second[shared_second]
                    && self.complementary(first[other], second[other_second])
                {
                    return Some(Some(first[shared]));
                }
            }
        }
        None
    }

    pub(super) fn and(&mut self, left: ValueId, right: ValueId) -> Result<ValueId, Error> {
        match (self.known(left), self.known(right)) {
            (Some(true), _) => Ok(right),
            (_, Some(true)) | (Some(false), _) => Ok(left),
            (_, Some(false)) => Ok(right),
            _ if left == right => Ok(left),
            _ if self.complementary(left, right) => self.flag(false),
            // `(a AND b) AND b` is its left side.
            _ if self
                .conjunction(left)
                .is_some_and(|parts| parts.contains(&right)) =>
            {
                Ok(left)
            }
            _ => match (self.seen_where(right, left)?, self.seen_where(left, right)?) {
                (Some(right), _) => self.and(left, right),
                (_, Some(left)) => self.and(left, right),
                _ => self.logic(LogicOp::And, left, right),
            },
        }
    }

    pub(super) fn or(&mut self, left: ValueId, right: ValueId) -> Result<ValueId, Error> {
        match (self.known(left), self.known(right)) {
            (Some(false), _) => Ok(right),
            (_, Some(false)) | (Some(true), _) => Ok(left),
            (_, Some(true)) => Ok(right),
            _ if left == right => Ok(left),
            _ => match self.rejoined(left, right) {
                Some(None) => self.flag(true),
                Some(Some(whole)) => Ok(whole),
                None => match self.or_by_table(left, right)? {
                    Some(whole) => Ok(whole),
                    None => self.logic(LogicOp::Or, left, right),
                },
            },
        }
    }

    pub(super) fn xor(&mut self, left: ValueId, right: ValueId) -> Result<ValueId, Error> {
        match (self.known(left), self.known(right)) {
            (Some(false), _) => Ok(right),
            (_, Some(false)) => Ok(left),
            (Some(true), _) => self.not(right),
            (_, Some(true)) => self.not(left),
            _ if left == right => self.flag(false),
            _ => self.logic(LogicOp::Xor, left, right),
        }
    }

    pub(super) fn not(&mut self, value: ValueId) -> Result<ValueId, Error> {
        if let Some(known) = self.known(value) {
            return self.flag(!known);
        }
        if let ValueKind::LogicNot { value: inner } = self.program.value(value)?.kind {
            return Ok(inner);
        }
        self.bit(ValueKind::LogicNot { value })
    }

    /// `condition ? if_true : if_false`, for two words or two lane bits.
    pub(super) fn select(
        &mut self,
        condition: ValueId,
        if_true: ValueId,
        if_false: ValueId,
    ) -> Result<ValueId, Error> {
        match self.known(condition) {
            Some(true) => return Ok(if_true),
            Some(false) => return Ok(if_false),
            None if if_true == if_false => return Ok(if_true),
            None => {}
        }
        // An arm that is itself a select on this predicate is the arm it would pick: a write
        // over a write made under the same predicate lets the value before both show
        // through, and a copy of such a write is what was written.
        let inner = |arm: ValueId, picks_true: bool| match self.kind(arm) {
            Some(ValueKind::Select {
                condition: earlier,
                if_true,
                if_false,
            }) if *earlier == condition => {
                if picks_true {
                    *if_true
                } else {
                    *if_false
                }
            }
            _ => arm,
        };
        let (if_true, if_false) = (inner(if_true, true), inner(if_false, false));
        if if_true == if_false {
            return Ok(if_true);
        }
        let ty = self.program.value(if_true)?.ty;
        let kind = ValueKind::Select {
            condition,
            if_true,
            if_false,
        };
        if ty == ValueType::Bool {
            return self.bit(kind);
        }
        self.program.add_value(ty, kind)
    }

    /// A lane bit computed from other values: one IR value per distinct computation, so two
    /// predicates that are the same computation are the same value.
    pub(super) fn bit(&mut self, kind: ValueKind) -> Result<ValueId, Error> {
        if let Some(id) = self.bits.get(&kind) {
            return Ok(*id);
        }
        let id = self.program.add_value(ValueType::Bool, kind.clone())?;
        self.bits.insert(kind, id);
        Ok(id)
    }
}
