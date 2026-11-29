mod cfg;
mod resources;
mod ssa;

pub(crate) use resources::Discovery;

use crate::model::{Error, Program, ShaderRegisters};

pub(crate) fn run(program: &Program, registers: &ShaderRegisters) -> Result<Discovery, Error> {
    cfg::validate(program)?;
    ssa::validate(program)?;
    resources::discover(program, registers)
}
