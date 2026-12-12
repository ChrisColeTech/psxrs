mod cfg;
pub(crate) mod cut;
mod fold;
mod liveness;
mod loops;
mod resources;
mod ssa;

pub(crate) use resources::Discovery;

use crate::model::{Error, Program, ShaderRegisters};

/// What the backend needs beside the IR: which values are live, and the resource plan.
pub(crate) struct Analysis {
    pub live: Vec<bool>,
    pub discovery: Discovery,
}

/// The block ends once, values are defined before use, and operand types match.
pub(crate) fn verify(program: &Program) -> Result<(), Error> {
    cfg::validate(program)?;
    ssa::validate(program)?;
    loops::validate(program)
}

/// Checks the program, folds constants in place, then finds the live values and resources.
pub(crate) fn run(program: &mut Program, registers: &ShaderRegisters) -> Result<Analysis, Error> {
    verify(program)?;
    fold::fold(program);
    let live = liveness::live(program);
    let discovery = resources::discover(program, registers, &live)?;
    Ok(Analysis { live, discovery })
}
