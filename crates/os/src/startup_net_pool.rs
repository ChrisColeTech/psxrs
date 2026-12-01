//! libSceNet memory pools: objects with ids a title creates before any socket or resolver,
//! asks about, and destroys at shutdown. Sockets live on the host, so nothing is ever taken
//! from a pool: it is kept for its id and its size. The name a title gives is a label no call
//! reads back, and is not kept.

use std::sync::{Arc, Mutex, MutexGuard};

use crate::{Registry, RegistryError, Value};

/// `SCE_NET_ERROR_*` is this base plus the BSD error number.
const NET_ERROR_BASE: u64 = 0x8041_0100;
const BAD_ID: u64 = NET_ERROR_BASE + 9;
const FAULT: u64 = NET_ERROR_BASE + 14;
const INVALID: u64 = NET_ERROR_BASE + 22;
const TABLE_FULL: u64 = NET_ERROR_BASE + 23;
/// Pools a process may hold at once; ids run from 1 to this.
const POOLS: usize = 32;
/// Pool size, the most ever in use, and in use now: three 64-bit words.
const STATS_BYTES: usize = 24;

/// The size of each live pool, by id less one.
type Pools = [Option<u32>; POOLS];
pub(crate) type Shared = Arc<Mutex<Pools>>;

/// Whether `id` names a live pool (libSceHttp is handed one at its start).
pub(crate) fn lives(pools: &Shared, id: u64) -> bool {
    slot(&mut lock(pools), id).is_some_and(|pool| pool.is_some())
}

/// Registers the pool calls and hands back the table they share.
pub(crate) fn register(registry: &mut Registry) -> Result<Shared, RegistryError> {
    let pools = Shared::default();
    let stats = Arc::clone(&pools);
    let shared = Arc::clone(&pools);
    registry.register(
        "libSceNet",
        "dgJBaeJnGpo",
        "sceNetPoolCreate",
        Arc::new(move |args| {
            let size = args.integer(1).unwrap_or(0) as u32;
            Ok(Value::Integer(create(&shared, size)))
        }),
    )?;
    let shared = Arc::clone(&pools);
    registry.register(
        "libSceNet",
        "K7RlrTkI-mw",
        "sceNetPoolDestroy",
        Arc::new(move |args| {
            let id = args.integer(0).unwrap_or(0);
            let removed = slot(&mut lock(&shared), id).and_then(Option::take);
            Ok(Value::Integer(if removed.is_some() { 0 } else { BAD_ID }))
        }),
    )?;
    registry.register(
        "libSceNet",
        "rMyh97BU5pY",
        "sceNetGetMemoryPoolStats",
        Arc::new(move |args| {
            let id = args.integer(0).unwrap_or(0);
            let output = args.integer(1).unwrap_or(0);
            // The pool is checked before the output.
            let Some(size) = slot(&mut lock(&stats), id).and_then(|pool| *pool) else {
                return Ok(Value::Integer(BAD_ID));
            };
            if output == 0 {
                return Ok(Value::Integer(INVALID));
            }
            let mut stats = [0u8; STATS_BYTES];
            stats[..8].copy_from_slice(&u64::from(size).to_le_bytes());
            let written = args.write_memory(output, &stats);
            Ok(Value::Integer(if written.is_ok() { 0 } else { FAULT }))
        }),
    )?;
    registry.register(
        "libSceNet",
        "iWQWrwiSt8A",
        "sceNetHtons",
        Arc::new(|args| {
            let host = args.integer(0).unwrap_or(0) as u16;
            Ok(Value::Integer(u64::from(host.swap_bytes())))
        }),
    )?;
    Ok(pools)
}

/// The lowest free id, or the table-full error; a pool of no bytes is refused first.
fn create(pools: &Shared, size: u32) -> u64 {
    if size == 0 {
        return INVALID;
    }
    let mut pools = lock(pools);
    match pools.iter().position(Option::is_none) {
        Some(index) => {
            pools[index] = Some(size);
            index as u64 + 1
        }
        None => TABLE_FULL,
    }
}

/// The table entry an id names. Ids are 32-bit: the upper half of the register is not read.
fn slot(pools: &mut Pools, id: u64) -> Option<&mut Option<u32>> {
    let index = (id as u32 as usize).checked_sub(1)?;
    pools.get_mut(index)
}

/// The table holds whole entries under any panic: every change is one slot assignment.
fn lock(pools: &Shared) -> MutexGuard<'_, Pools> {
    match pools.lock() {
        Ok(pools) => pools,
        Err(poisoned) => poisoned.into_inner(),
    }
}
