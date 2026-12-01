//! libSceNetCtl's connection callbacks, for a console with no network connected: a title
//! registers a function, and `sceNetCtlCheckCallback` calls it once with the "disconnected"
//! event, since that is the only thing that ever happens to the connection.

use std::sync::{Arc, Mutex, MutexGuard};

use crate::{GuestCall, Registry, RegistryError, Value};

const CALLBACK_MAX: u64 = 0x8041_2103;
const ID_NOT_FOUND: u64 = 0x8041_2104;
const INVALID_ID: u64 = 0x8041_2105;
const INVALID_ADDR: u64 = 0x8041_2107;
const EVENT_DISCONNECTED: u64 = 1;
const CALLBACKS: usize = 8;

#[derive(Clone, Copy)]
struct Callback {
    function: u64,
    argument: u64,
    /// Whether it has been called with the disconnected event.
    told: bool,
}

type Table = [Option<Callback>; CALLBACKS];
type Shared = Arc<Mutex<Table>>;

pub(crate) fn register(registry: &mut Registry) -> Result<(), RegistryError> {
    let table = Shared::default();
    let shared = Arc::clone(&table);
    registry.register(
        "libSceNetCtl",
        "UJ+Z7Q+4ck0",
        "sceNetCtlRegisterCallback",
        Arc::new(move |args| {
            let function = args.integer(0).unwrap_or(0);
            let argument = args.integer(1).unwrap_or(0);
            let output = args.integer(2).unwrap_or(0);
            if function == 0 || output == 0 {
                return Ok(Value::Integer(INVALID_ADDR));
            }
            let mut table = lock(&shared);
            let Some(id) = table.iter().position(Option::is_none) else {
                return Ok(Value::Integer(CALLBACK_MAX));
            };
            if args
                .write_memory(output, &(id as u32).to_le_bytes())
                .is_err()
            {
                return Ok(Value::Integer(INVALID_ADDR));
            }
            table[id] = Some(Callback {
                function,
                argument,
                told: false,
            });
            Ok(Value::Integer(0))
        }),
    )?;
    let shared = Arc::clone(&table);
    registry.register(
        "libSceNetCtl",
        "Rqm2OnZMCz0",
        "sceNetCtlUnregisterCallback",
        Arc::new(move |args| {
            let id = args.integer(0).unwrap_or(0) as u32 as usize;
            let mut table = lock(&shared);
            let Some(entry) = table.get_mut(id) else {
                return Ok(Value::Integer(INVALID_ID));
            };
            let removed = entry.take().is_some();
            Ok(Value::Integer(if removed { 0 } else { ID_NOT_FOUND }))
        }),
    )?;
    registry.register(
        "libSceNetCtl",
        "iQw3iQPhvUQ",
        "sceNetCtlCheckCallback",
        Arc::new(move |args| {
            // The table is released before the title's code runs: a callback may register or
            // unregister.
            for callback in untold(&mut lock(&table)) {
                args.guest_call(GuestCall::Function {
                    entry: callback.function,
                    arguments: [EVENT_DISCONNECTED, callback.argument, 0, 0],
                })?;
            }
            Ok(Value::Integer(0))
        }),
    )
}

/// The callbacks that have not been told of the disconnection, marked as told.
fn untold(table: &mut Table) -> Vec<Callback> {
    let waiting = table.iter_mut().flatten().filter(|entry| !entry.told);
    waiting
        .map(|entry| {
            entry.told = true;
            *entry
        })
        .collect()
}

/// The table holds whole entries under any panic: every change is one slot assignment.
fn lock(table: &Shared) -> MutexGuard<'_, Table> {
    match table.lock() {
        Ok(table) => table,
        Err(poisoned) => poisoned.into_inner(),
    }
}
