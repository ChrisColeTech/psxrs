use std::collections::HashSet;

use crate::model::{Error, Loop, Program, ValueId, ValueKind, ValueType};

fn invalid(index: usize, reason: impl std::fmt::Display) -> Error {
    Error::InvalidIr(format!("loop {index}: {reason}"))
}

fn check(program: &Program, index: usize, repeated: &Loop) -> Result<(), Error> {
    let (values, effects) = (&repeated.values, &repeated.effects);
    if values.start > values.end || values.end as usize > program.values.len() {
        return Err(invalid(index, "its values are outside the arena"));
    }
    if effects.start > effects.end || effects.end as usize > program.block.len() {
        return Err(invalid(index, "its effects are outside the block"));
    }
    let defined = |id: ValueId| id.0 < values.end;
    if program.value(repeated.again)?.ty != ValueType::Bool || !defined(repeated.again) {
        return Err(invalid(index, "its condition is not a lane bit it defines"));
    }
    for carry in &repeated.carried {
        let variable = program.value(carry.variable)?;
        if variable.kind != ValueKind::Carried || !values.contains(&carry.variable.0) {
            let reason = format!("value {} is not one of its variables", carry.variable.0);
            return Err(invalid(index, reason));
        }
        let (initial, next) = (program.value(carry.initial)?, program.value(carry.next)?);
        if initial.ty != variable.ty || next.ty != variable.ty {
            let reason = format!("variable {} changes type", carry.variable.0);
            return Err(invalid(index, reason));
        }
        if carry.initial.0 >= values.start || !defined(carry.next) {
            let reason = format!(
                "variable {} is fed from outside its reach",
                carry.variable.0
            );
            return Err(invalid(index, reason));
        }
    }
    Ok(())
}

/// Every loop names ranges that exist, loops nest or are disjoint, and every loop variable
/// belongs to exactly one loop, with sources of its own type that are defined where the loop
/// reads them.
pub(crate) fn validate(program: &Program) -> Result<(), Error> {
    let mut owned = HashSet::new();
    for (index, repeated) in program.loops.iter().enumerate() {
        check(program, index, repeated)?;
        for carry in &repeated.carried {
            if !owned.insert(carry.variable) {
                return Err(invalid(index, "a variable is carried twice"));
            }
        }
        for other in &program.loops[..index] {
            let (a, b) = (&repeated.values, &other.values);
            let apart = a.end <= b.start || b.end <= a.start;
            let nested =
                (a.start <= b.start && b.end <= a.end) || (b.start <= a.start && a.end <= b.end);
            if !apart && !nested {
                return Err(invalid(index, "it overlaps another loop"));
            }
        }
    }
    for (index, value) in program.values.iter().enumerate() {
        if value.kind == ValueKind::Carried && !owned.contains(&ValueId(index as u32)) {
            let reason = format!("value {index} is a loop variable no loop carries");
            return Err(Error::InvalidIr(reason));
        }
    }
    Ok(())
}
