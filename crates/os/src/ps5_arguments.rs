//! `getargc()` and `getargv()`: the argument count and the address of the argument vector the
//! process was started with (the values its entry point received), for code that wants them
//! outside `main`. The backend that starts the process says where it put them.
//! reference-matched: rps5e `ps5hle/kernel_ext.rs:131-140,1252-1253`.

use std::sync::Arc;

use crate::{Registry, RegistryError, Value};

const LIBRARY: &str = "libkernel";

/// What the process was started with: the count and the guest address of `argv[0]`'s slot.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ProcessArguments {
    pub count: u32,
    pub vector: u64,
}

pub(crate) fn register(
    registry: &mut Registry,
    arguments: ProcessArguments,
) -> Result<(), RegistryError> {
    registry.register_with_arity(
        LIBRARY,
        "iKJMWrAumPE",
        "getargc",
        0,
        Arc::new(move |_| Ok(Value::Integer(u64::from(arguments.count)))),
    )?;
    registry.register_with_arity(
        LIBRARY,
        "FJmglmTMdr4",
        "getargv",
        0,
        Arc::new(move |_| Ok(Value::Integer(arguments.vector))),
    )
}
