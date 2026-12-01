//! `sceAgcInit_0090(state *, version)`, `sceAgcGetRegisterDefaults2(version)` and its
//! `Internal` form. The last two answer the address of a register-defaults object, which the
//! title walks to find a register group by its key:
//!
//! | Offset | Field |
//! |---|---|
//! | 0x00 | four pointers, one per table, to its groups' pointers (null without groups) |
//! | 0x20 | four register counts |
//! | 0x30 | pointer to the types: 12 bytes each (key, `index << 2 | table` and sizes, 0) |
//! | 0x38 | type count |
//!
//! Each group pointer is to a run of `(register, value)` pairs. `sceAgcInit` builds both
//! objects of its version, the getters build them if it has not run, and each is built once.
//!
//! **Only version 13 has data here**; another version stops by name. It is the one Tetris
//! Forever passes, and the references agree on all of it.
//!
//! reference-matched: the layout is rps5e `agc/defaults.rs:9-19,97-144` and AnyPS5
//! `Command/src/RegisterDefaults.cpp`, and Tetris Forever's own search (`0x140a7c830`) walks
//! it. Neither reference writes the state. Not done, because the references disagree on what
//! it holds: the driver's table at `0xfe0040000`, which shaders can read (rps5e
//! `agc/defaults.rs:191-266`, AnyPS5 `Execution/src/Driver/Lifecycle.cpp:78-115`). It is not
//! mapped, so reading it stops with its address.

mod tables;

use std::sync::{Arc, Mutex};

use super::{LIBRARY, refuse, value};
use crate::{Args, Registry, RegistryError, Value};
use tables::Defaults;

const VERSION: u32 = 13;
const READ_WRITE: u32 = 3;
const PAGE: u64 = 0x4000;

/// The guest addresses of the public and the internal object, once built.
type Built = Arc<Mutex<Option<[u64; 2]>>>;

/// What a call does with the two objects' addresses.
type Answer = fn([u64; 2]) -> u64;

/// NID, name, which argument is the version, and the answer.
const CALLS: [(&str, &str, usize, Answer); 3] = [
    ("23LRUSvYu1M", "sceAgcInit_0090", 1, |_| 0),
    ("2JtWUUiYBXs", "sceAgcGetRegisterDefaults2", 0, |built| {
        built[0]
    }),
    (
        "wRbq6ZjNop4",
        "sceAgcGetRegisterDefaults2Internal",
        0,
        |built| built[1],
    ),
];

pub(super) fn register(registry: &mut Registry) -> Result<(), RegistryError> {
    let built = Built::default();
    for (nid, name, version, answer) in CALLS {
        let built = Arc::clone(&built);
        let function = Arc::new(move |args: &dyn Args| {
            let version = value(args, version) as u32;
            if version != VERSION {
                let detail = format!("register defaults of version {version} (only {VERSION})");
                return Err(refuse(name, detail));
            }
            let mut built = built
                .lock()
                .map_err(|_| RegistryError::new(LIBRARY, "defaults", "lock poisoned"))?;
            let addresses = match *built {
                Some(addresses) => addresses,
                None => *built.insert([build(args, "public")?, build(args, "internal")?]),
            };
            Ok(Value::Integer(answer(addresses)))
        });
        registry.register_with_arity(LIBRARY, nid, name, version + 1, function)?;
    }
    Ok(())
}

/// Puts one object into guest memory of its own.
fn build(args: &dyn Args, set: &'static str) -> Result<u64, RegistryError> {
    let defaults = Defaults::read(set)?;
    let bytes = defaults.bytes().div_ceil(PAGE) * PAGE;
    let base = args.map_memory(0, bytes, READ_WRITE, 0, u64::MAX, PAGE)?;
    if base == 0 {
        let detail = format!("no guest memory for the {set} defaults ({bytes:#x} bytes)");
        return Err(RegistryError::new(LIBRARY, "defaults", detail));
    }
    args.write_memory(base, &defaults.at(base))?;
    Ok(base)
}
