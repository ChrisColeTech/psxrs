//! Process-level queries with no state: `getpagesize` (16 KiB pages) and the yields
//! (`sched_yield`, `scePthreadYield`), which give up the host thread's time slice and return 0.
//! reference-matched: shadPS4Plus `src/core/libraries/kernel/kernel.cpp:222-224,283` and
//! `threads/pthread.cpp:330-337,683-688`.

use std::sync::Arc;

use crate::{Registry, RegistryError, Value};

const LIBKERNEL: &str = "libkernel";
const PAGE_SIZE: u64 = 0x4000;
const INVALID: u64 = 0x8002_0016;
/// The refusal kind of a guest-raised fatal exception.
const GUEST_FATAL: &str = "guest-fatal";

pub(crate) fn register(registry: &mut Registry) -> Result<(), RegistryError> {
    registry.register(
        LIBKERNEL,
        "k+AXqu2-eBc",
        "getpagesize",
        Arc::new(|_| Ok(Value::Integer(PAGE_SIZE))),
    )?;
    // The runtime models a base PS4, not a PS4 Pro in Neo mode: 0. reference-matched (both
    // default to the base console unless configured): shadPS4Plus `kernel/process.cpp:19-22`
    // with `common/config.cpp:133` (`isPS4Pro` false); PS4Recomp
    // `runtime/modules/libkernel/ps4_kernel_sys.c:31-42`.
    registry.register_with_arity(
        LIBKERNEL,
        "WslcK1FQcGI",
        "sceKernelIsNeoMode",
        0,
        Arc::new(|_| Ok(Value::Integer(0))),
    )?;
    // The general-purpose output and input pins exist on development kits only (front-panel
    // LEDs and switches): a retail console accepts the output bits and does nothing with them,
    // and reads no input bits. reference-matched: shadPS4Plus `kernel/kernel.cpp:226-236`,
    // PS4Recomp `ps4_kernel_sys.c:92-96,179-183` (both: 0 on non-devkit consoles).
    for (nid, name, arity) in [
        ("ca7v6Cxulzs", "sceKernelSetGPO", 1),
        ("4oXYe9Xmk0Q", "sceKernelGetGPI", 0),
    ] {
        registry.register_with_arity(
            LIBKERNEL,
            nid,
            name,
            arity,
            Arc::new(|_| Ok(Value::Integer(0))),
        )?;
    }
    // No address sanitizer runs, so there is no malloc/new replacement table: null (PS4Recomp
    // `ps4_kernel_sys.c:274-282`; AnyPS5-ps4 `System/src/Sanitizer.cpp:13-21` returns a table of
    // null entries, which libc treats the same way: Burst Re:Newal's libc `0x141422414` branches
    // to one path on a null result or a null entry).
    for (nid, name) in [
        ("py6L8jiVAN8", "sceKernelGetSanitizerMallocReplaceExternal"),
        ("bnZxYgAFeA0", "sceKernelGetSanitizerNewReplaceExternal"),
    ] {
        registry.register_with_arity(
            LIBKERNEL,
            nid,
            name,
            0,
            Arc::new(|_| Ok(Value::Integer(0))),
        )?;
    }
    // No guest signal trampoline exists in this runtime, so no program counter is a signal return.
    // reference-matched: AnyPS5-ps4 `core/libs/prx/libkernel/System/src/Signals.cpp:663-666`,
    // PS4Recomp `pkg/runtime/modules/libkernel/ps4_kernel_sys.c:269-272`.
    registry.register(
        LIBKERNEL,
        "crb5j7mkk1c",
        "_is_signal_return",
        Arc::new(|_| Ok(Value::Integer(0))),
    )?;
    // A debug print a title's libc may make with a module-info pointer: the console prints the
    // information and returns 0. reference-matched: PS4Recomp
    // `pkg/runtime/modules/libkernel/ps4_kernel_sys.c:406-409` (a message, then 0).
    registry.register_with_arity(
        LIBKERNEL,
        "Wl2o5hOVZdw",
        "sceKernelPrintBacktraceWithModuleInfo",
        1,
        Arc::new(|args| {
            let info = args.integer(0).unwrap_or(0);
            eprintln!("[libkernel] sceKernelPrintBacktraceWithModuleInfo({info:#x})");
            Ok(Value::Integer(0))
        }),
    )?;
    // The guest reports a fatal error: a nonzero second argument is EINVAL, otherwise the process
    // stops here, naming the guest's error code. reference-matched: shadPS4Plus
    // `src/core/libraries/kernel/threads/exception.cpp:151-165,173-175`.
    for (nid, name) in [
        ("OMDRKKAZ8I4", "sceKernelDebugRaiseException"),
        ("zE-wXIZjLoM", "sceKernelDebugRaiseExceptionOnReleaseMode"),
    ] {
        registry.register(
            LIBKERNEL,
            nid,
            name,
            Arc::new(move |args| {
                if args.integer(1).unwrap_or(0) != 0 {
                    return Ok(Value::Integer(INVALID));
                }
                let error = args.integer(0).unwrap_or(0) as u32;
                Err(RegistryError::new(
                    GUEST_FATAL,
                    format!("{LIBKERNEL}:{nid}:{name}"),
                    format!("guest raised error {error:#x}"),
                ))
            }),
        )?;
    }
    for (nid, name) in [
        ("6XG4B33N09g", "sched_yield"),
        ("T72hz6ffq08", "scePthreadYield"),
    ] {
        registry.register(
            LIBKERNEL,
            nid,
            name,
            Arc::new(|_| {
                std::thread::yield_now();
                Ok(Value::Integer(0))
            }),
        )?;
    }
    Ok(())
}
