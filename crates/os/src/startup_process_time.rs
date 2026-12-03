//! Process clocks and the process's end: `sceKernelGetProcessTime` (microseconds since the
//! process started), `sceKernelGetProcessTimeCounter` (TSC ticks since then),
//! `sceKernelGetProcessTimeCounterFrequency` and `sceKernelReadTsc` over the host TSC (whose rate
//! `sceKernelGetTscFrequency` already reports), `sceKernelSleep`, `sceKernelIsAddressSanitizerEnabled`
//! (no sanitizer), and `getpid`. `_exit` and `__stack_chk_fail` end the guest: the run stops naming
//! the exit status or the smashed stack, the way the guest-raised exceptions do.
//! reference-matched: shadPS4Plus `kernel/time.cpp:37-52,113-115,551-559` (process time from the
//! initial counter, the counter frequency = the TSC frequency, ReadTsc = the counter),
//! `memory.cpp:383-386` (sanitizer false), `threads/pthread.cpp:339-341` (`getpid` = the caller's
//! id), `kernel.cpp:79-81,281` and `process.cpp:220` (`__stack_chk_fail` unreachable; `_exit` ends
//! the process).

use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use crate::services::platform;
use crate::startup_sync::current_thread;
use crate::{Registry, RegistryError, Value};

const LIBKERNEL: &str = "libkernel";
/// The refusal kind of a guest that ends itself.
const GUEST_END: &str = "guest-exit";

struct Start {
    instant: Instant,
    counter: u64,
}

fn start() -> &'static Start {
    static START: OnceLock<Start> = OnceLock::new();
    START.get_or_init(|| Start {
        instant: Instant::now(),
        counter: platform::read_tsc(),
    })
}

/// Microseconds since the process started, for the families that stamp it into a status.
pub(crate) fn process_micros() -> u64 {
    start().instant.elapsed().as_micros() as u64
}

type Clock = fn() -> Result<u64, RegistryError>;

pub(crate) fn register(registry: &mut Registry) -> Result<(), RegistryError> {
    start();
    let clocks: [(&str, &str, Clock); 4] = [
        ("4J2sUJmuHZQ", "sceKernelGetProcessTime", || {
            Ok(start().instant.elapsed().as_micros() as u64)
        }),
        ("fgxnMeTNUtY", "sceKernelGetProcessTimeCounter", || {
            Ok(platform::read_tsc().wrapping_sub(start().counter))
        }),
        (
            "BNowx2l588E",
            "sceKernelGetProcessTimeCounterFrequency",
            platform::tsc_frequency,
        ),
        ("-2IRUCO--PM", "sceKernelReadTsc", || {
            Ok(platform::read_tsc())
        }),
    ];
    for (nid, name, clock) in clocks {
        registry.register_with_arity(
            LIBKERNEL,
            nid,
            name,
            0,
            Arc::new(move |_| Ok(Value::Integer(clock()?))),
        )?;
    }
    let lifecycle = registry.lifecycle();
    registry.register_with_arity(
        LIBKERNEL,
        "-ZR+hG7aDHw",
        "sceKernelSleep",
        1,
        Arc::new(move |args| {
            let seconds = args.integer(0).unwrap_or(0) & u64::from(u32::MAX);
            lifecycle.sleep(Duration::from_secs(seconds), "sceKernelSleep")?;
            Ok(Value::Integer(0))
        }),
    )?;
    registry.register_with_arity(
        LIBKERNEL,
        "jh+8XiK4LeE",
        "sceKernelIsAddressSanitizerEnabled",
        0,
        Arc::new(|_| Ok(Value::Integer(0))),
    )?;
    for library in [LIBKERNEL, "libScePosix"] {
        registry.register_with_arity(
            library,
            "HoLVWNanBBc",
            "getpid",
            0,
            Arc::new(|args| Ok(Value::Integer(current_thread(args)?))),
        )?;
    }
    register_ends(registry)
}

fn register_ends(registry: &mut Registry) -> Result<(), RegistryError> {
    registry.register_with_arity(
        LIBKERNEL,
        "6Z83sYWFlA8",
        "_exit",
        1,
        Arc::new(|args| {
            let status = args.integer(0).unwrap_or(0) as u32 as i32;
            Err(RegistryError::new(
                GUEST_END,
                format!("{LIBKERNEL}:6Z83sYWFlA8:_exit"),
                format!("guest exited with status {status}"),
            ))
        }),
    )?;
    registry.register_with_arity(
        LIBKERNEL,
        "Ou3iL1abvng",
        "__stack_chk_fail",
        0,
        Arc::new(|_| {
            Err(RegistryError::new(
                GUEST_END,
                format!("{LIBKERNEL}:Ou3iL1abvng:__stack_chk_fail"),
                "guest detected a smashed stack (stack canary mismatch)",
            ))
        }),
    )
}
