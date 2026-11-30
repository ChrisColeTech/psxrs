//! `sceKernelWaitEventFlag` and `sceKernelPollEventFlag` (`startup_event_flags.rs` has the
//! object and its provenance): wait mode 1 AND / 2 OR, clear mode 0x10 all / 0x20 the waited
//! bits, the result pattern written whatever the outcome, the timeout's remainder written back.

use std::sync::Arc;

use crate::startup_blocking::{Timeout, step};
use crate::startup_event_flags::{Flag, Flags, INVALID, NO_SUCH};
use crate::startup_sync::State;
use crate::{Args, Registry, RegistryError, Value};

const PERMISSION: u64 = 0x8002_0001;
const ACCESS: u64 = 0x8002_000d;
const BUSY: u64 = 0x8002_0010;
const TIMED_OUT: u64 = 0x8002_003c;
const CANCELED: u64 = 0x8002_0055;

pub(crate) fn register(
    registry: &mut Registry,
    flags: &Flags,
    sync: &State,
) -> Result<(), RegistryError> {
    for (nid, name, blocking) in [
        ("JTvBflhYazQ", "sceKernelWaitEventFlag", true),
        ("9lvj5DjHZiA", "sceKernelPollEventFlag", false),
    ] {
        let (state, sync) = (flags.clone(), Arc::clone(sync));
        registry.register(
            "libkernel",
            nid,
            name,
            Arc::new(move |args| wait(args, &state, &sync, blocking, name)),
        )?;
    }
    Ok(())
}

fn wait(
    args: &dyn Args,
    flags: &Flags,
    sync: &State,
    blocking: bool,
    name: &'static str,
) -> Result<Value, RegistryError> {
    let Some(entry) = flags.find(args.integer(0).unwrap_or(0))? else {
        return Ok(Value::Integer(NO_SUCH));
    };
    let (bits, mode) = (
        args.integer(1).unwrap_or(0),
        args.integer(2).unwrap_or(0) as u32,
    );
    let any = match mode & 0xf {
        1 => false,
        2 => true,
        _ => return Ok(Value::Integer(INVALID)),
    };
    if bits == 0 || !matches!(mode & 0xf0, 0 | 0x10 | 0x20) {
        return Ok(Value::Integer(INVALID));
    }
    let timeout_pointer = if blocking {
        args.integer(4).unwrap_or(0)
    } else {
        0
    };
    let timeout = Timeout::read(args, timeout_pointer)?;
    let mut flag = entry.lock()?;
    if !flag.multi && flag.waiters > 0 {
        return Ok(Value::Integer(PERMISSION));
    }
    let cancels = flag.cancels;
    let ready = |flag: &Flag| {
        if any {
            flag.bits & bits != 0
        } else {
            flag.bits & bits == bits
        }
    };
    let mut code = 0;
    flag.waiters += 1;
    while !ready(&flag) {
        if flag.deleted || flag.cancels != cancels {
            code = if flag.deleted { ACCESS } else { CANCELED };
            break;
        }
        if !blocking {
            code = BUSY;
            break;
        }
        let (guard, late) = step(sync, &entry.wake, flag, timeout.deadline(), name)?;
        flag = guard;
        if late {
            code = TIMED_OUT;
            break;
        }
    }
    flag.waiters -= 1;
    let result = args.integer(3).unwrap_or(0);
    if result != 0 {
        args.write_memory(result, &flag.bits.to_le_bytes())?;
    }
    timeout.write_remaining(args)?;
    if code == 0 {
        match mode & 0xf0 {
            0x10 => flag.bits = 0,
            0x20 => flag.bits &= !bits,
            _ => {}
        }
    }
    Ok(Value::Integer(code))
}
