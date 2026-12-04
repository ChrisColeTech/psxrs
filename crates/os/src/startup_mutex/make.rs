//! What the lift image's F6 code asks the host for (docs/waves/RUNTIME-LANE.md, F6): the image
//! keeps every mutex's and condition's state in its guest object, so the host only makes objects.
//! A handle that still holds a static initializer (a mutex's 0 or 1, a condition's 0) is made here
//! on its first use, as os's own calls make it; the answer is the object's address, 0 for none.

use std::sync::Arc;

use crate::startup_attributes::read_pointer;
use crate::startup_sync::{State, objects};
use crate::{Args, Registry, RegistryError, Value};

/// "PSXRCND!": a condition's seal (`startup_cond.rs`), beside the mutexes' "PSXRMTX!".
pub const COND_SEAL: u64 = 0x5053_5852_434e_4421;
/// Every other name of a libkernel call (POSIX, PS4 and PS5), as (its NID, the libkernel NID whose
/// work it is): F6 must answer each name of a call it answers, or a signal through one name misses
/// a waiter through another (the PS5 `pthread_cond_signal`).
pub fn aliases() -> Vec<(&'static str, &'static str)> {
    use crate::{ps5_hle::posix_threads, startup_posix};
    let named = |(alias, _, target): (&'static str, &'static str, &'static str)| (alias, target);
    let posix = startup_posix::ALIASES.iter().map(|a| (a.0, a.1, a.2));
    let ps5 = posix_threads::ALIASES.iter().copied();
    posix.chain(ps5).map(named).collect()
}

/// The calls, in the order the image numbers them (`LX_SYNC_MAKE` and the next).
pub const PROTOCOL: [&str; 2] = ["sync_mutex_make", "sync_cond_make"];

pub(crate) fn register(registry: &mut Registry, state: &State) -> Result<(), RegistryError> {
    let library = super::image::RUNTIME_LIBRARY;
    let mutexes = Arc::clone(state);
    registry.register(
        library,
        PROTOCOL[0],
        PROTOCOL[0],
        Arc::new(move |args| mutex(args, &mutexes)),
    )?;
    let conditions = Arc::clone(state);
    registry.register(
        library,
        PROTOCOL[1],
        PROTOCOL[1],
        Arc::new(move |args| condition(args, &conditions)),
    )
}

fn mutex(args: &dyn Args, state: &State) -> Result<Value, RegistryError> {
    let pointer = args.integer(0).unwrap_or(0);
    if pointer == 0 || read_pointer(args, pointer)? == super::DESTROYED {
        return Ok(Value::Integer(0));
    }
    let mut values = objects(state, PROTOCOL[0])?;
    let address = super::resolve(args, state, &mut values, pointer, PROTOCOL[0])?;
    Ok(Value::Integer(address.unwrap_or(0)))
}

fn condition(args: &dyn Args, state: &State) -> Result<Value, RegistryError> {
    let pointer = args.integer(0).unwrap_or(0);
    if pointer == 0 {
        return Ok(Value::Integer(0));
    }
    let mut values = objects(state, PROTOCOL[1])?;
    let address = crate::startup_cond::condition(args, state, &mut values, pointer)?;
    Ok(Value::Integer(address))
}
