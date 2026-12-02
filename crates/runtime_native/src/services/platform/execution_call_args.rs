use std::collections::BTreeMap;

use windows_sys::Win32::System::Diagnostics::Debug::{CONTEXT, EXCEPTION_RECORD};
use windows_sys::Win32::System::Threading::GetCurrentThreadStackLimits;

use super::execution_dynamic::DynamicMappings;
use super::execution_guest_calls::GuestCalls;
use super::execution_protect;
use crate::{Args, Value};

pub(crate) fn dispatch(
    record: *mut EXCEPTION_RECORD,
    context: *mut CONTEXT,
    imports: &BTreeMap<u64, (String, String)>,
    registry: &os::Registry,
    dynamic: DynamicMappings,
    guest_calls: GuestCalls,
    main_thread: u32,
) -> Result<(), ()> {
    // SAFETY: both records are live during the vectored exception callback.
    let (address, registers, xmm, rsp) = unsafe {
        let first = std::ptr::addr_of!((*context).Anonymous.Anonymous.Xmm0);
        let mut xmm = [0; 8];
        for (index, value) in xmm.iter_mut().enumerate() {
            let register = std::ptr::read(first.add(index));
            *value = register.Low as u128 | ((register.High as u64 as u128) << 64);
        }
        (
            (*record).ExceptionAddress as u64,
            [
                (*context).Rdi,
                (*context).Rsi,
                (*context).Rdx,
                (*context).Rcx,
                (*context).R8,
                (*context).R9,
            ],
            xmm,
            (*context).Rsp,
        )
    };
    let (library, nid) = imports.get(&address).ok_or(())?;
    // SAFETY: RSP points at the guest return address for this indirect import call.
    let caller = unsafe { *(rsp as *const u64) };
    // SAFETY: a SysV call places its return address at RSP and subsequent arguments above it.
    let stack = unsafe { std::ptr::read((rsp + 8) as *const [u64; 4]) };
    let thread_pointer = GuestCalls::current().1;
    let args = NativeCallArgs {
        registers,
        xmm,
        stack,
        dynamic,
        thread_pointer,
        guest_calls,
        stack_limits: stack_limits(),
    };
    let result = registry.call(os::Call {
        backend: os::Backend::Native,
        thread: GuestCalls::current().0,
        module: library,
        nid,
        caller,
        args: &args,
    });
    if std::env::var_os("PSXRS_THREAD_TRACE").is_some() && lifecycle_nid(nid) {
        eprintln!(
            "thread-lifecycle backend=native thread={} nid={} result={result:?}",
            GuestCalls::current().0,
            nid
        );
    }
    if std::env::var_os("PSXRS_X5_IMPORT_TRACE").is_some() {
        eprintln!(
            "native import: {library}:{nid} caller={caller:#x} tp={thread_pointer:#x} args={registers:x?} result={result:?}"
        );
    }
    let value = match result {
        Ok(value) => value,
        Err(error) => return super::execution_stop::dispatch_refusal(context, &error, main_thread),
    };
    // SAFETY: resumes at the RET following this generated one-byte breakpoint stub.
    unsafe {
        match value {
            Value::Integer(value) => (*context).Rax = value,
            Value::Float(value) => (*context).Anonymous.Anonymous.Xmm0.Low = value.to_bits(),
        }
        (*context).Rip = address + 1;
    }
    Ok(())
}

fn lifecycle_nid(nid: &str) -> bool {
    matches!(
        nid,
        "6UgtwV+0zb4" | "62KCwEMmzcM" | "aI+OeCz8xrQ" | "3PtV6p3QNX4" | "WKAXJ4XBPQ4"
    )
}

struct NativeCallArgs {
    registers: [u64; 6],
    xmm: [u128; 8],
    stack: [u64; 4],
    dynamic: DynamicMappings,
    thread_pointer: u64,
    guest_calls: GuestCalls,
    stack_limits: (u64, u64),
}

impl Args for NativeCallArgs {
    fn integer(&self, index: usize) -> Option<u64> {
        self.registers.get(index).copied()
    }

    fn xmm(&self, index: usize) -> Option<u128> {
        self.xmm.get(index).copied()
    }

    fn trace_xmm(&self, _index: usize) -> Option<u128> {
        None
    }

    fn stack(&self, index: usize) -> Option<u64> {
        self.stack.get(index).copied()
    }

    fn read_memory(&self, address: u64, bytes: &mut [u8]) -> Result<(), os::RegistryError> {
        execution_protect::check(&self.dynamic, (address, bytes.len()), false)?;
        // SAFETY: native guest pointers are identity mapped and live for the import call.
        unsafe {
            std::ptr::copy_nonoverlapping(address as *const u8, bytes.as_mut_ptr(), bytes.len())
        };
        Ok(())
    }

    fn write_memory(&self, address: u64, bytes: &[u8]) -> Result<(), os::RegistryError> {
        execution_protect::check(&self.dynamic, (address, bytes.len()), true)?;
        // SAFETY: native guest pointers are identity mapped and the HLE contract validates outputs.
        unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr(), address as *mut u8, bytes.len()) };
        Ok(())
    }

    fn map_memory(
        &self,
        hint: u64,
        size: u64,
        protection: u32,
        _flags: u64,
        _physical: u64,
        alignment: u64,
    ) -> Result<u64, os::RegistryError> {
        self.dynamic
            .map(hint, size, protection, alignment)
            .map_err(|error| os::RegistryError::new("guest memory", "map", error.to_string()))
    }

    fn protect_memory(&self, start: u64, size: u64, bits: u32) -> Result<(), os::RegistryError> {
        execution_protect::protect_guest(&self.dynamic, (start, size), bits)
    }

    fn memory_protection(&self, address: u64) -> Result<Option<u32>, os::RegistryError> {
        self.dynamic.protected().asked.reported(address)
    }

    fn thread_pointer(&self) -> Option<u64> {
        Some(self.thread_pointer)
    }

    fn guest_call(&self, call: os::GuestCall) -> Result<os::GuestCallResult, os::RegistryError> {
        self.guest_calls.call(call)
    }

    fn describe_integer(&self, _index: usize, value: u64) -> String {
        if value >= self.stack_limits.0 && value < self.stack_limits.1 {
            "stack".to_owned()
        } else {
            format!("{value:#x}")
        }
    }
}

fn stack_limits() -> (u64, u64) {
    let mut low = 0usize;
    let mut high = 0usize;
    // SAFETY: writes this thread's TEB stack limits into valid outputs.
    unsafe { GetCurrentThreadStackLimits(&mut low, &mut high) };
    (low as u64, high as u64)
}
