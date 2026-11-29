use std::sync::Arc;

use crate::services::platform::execution::{ThreadBinding, call_guest, verify_stack_limits};
use crate::threads::{self, GuestThread, GuestThreadResult, ThreadBody};
use crate::{EntryTable, LoadedPackage, NativeArgs, RuntimeError, SyntheticHooks, Value};

pub(crate) fn run_guest_threads(
    package: &LoadedPackage,
    entries: &EntryTable,
    hooks: &SyntheticHooks,
    tls_slot: u32,
) -> Result<Vec<GuestThreadResult>, RuntimeError> {
    let thread_count = hooks.thread_count;
    let stack_size = hooks.stack_size;
    let entries = entries.clone();
    let hooks = hooks.clone();
    let body: ThreadBody = Arc::new(move |guest: &mut GuestThread| {
        guest.tcb[0] = guest.id as u64;
        let _binding = ThreadBinding::new(tls_slot, guest.tcb.as_mut_ptr().cast())?;
        verify_stack_limits(hooks.stack_size)?;
        guest
            .trace
            .push(format!("thread:{}:stack-limits", guest.id));
        run_callbacks(guest, &hooks)?;
        let tls_value = (guest.id + 1) as u8;
        for bytes in guest.module_tls.values_mut() {
            bytes[0] = tls_value;
        }
        let raw_result = call_guest(hooks.thread_entry)?;
        guest.trace.push(format!("thread:{}:guest", guest.id));
        let args = fixture_args(guest.id);
        let result = entries.call_host(&hooks.host_library, &hooks.host_nid, &args)?;
        guest
            .trace
            .push(format!("thread:{}:nid:{}", guest.id, value_name(result)));
        call_guest(hooks.callback)?;
        guest.trace.push(format!("thread:{}:callback", guest.id));
        guest
            .trace
            .push(format!("thread:{}:raw:{raw_result}", guest.id));
        call_guest(hooks.red_zone_leaf)?;
        guest.trace.push(format!("thread:{}:red-zone", guest.id));
        if !guest.module_tls.values().all(|bytes| bytes[0] == tls_value) {
            return Err(RuntimeError::new(
                "guest TLS",
                guest.id.to_string(),
                "module block was not isolated",
            ));
        }
        guest
            .trace
            .push(format!("thread:{}:tls-isolated", guest.id));
        for address in hooks.tls_callbacks.iter().rev() {
            call_guest(*address)?;
            guest
                .trace
                .push(format!("thread:{}:tls-detach:{address:#x}", guest.id));
        }
        Ok(())
    });
    let modules: Vec<_> = package
        .manifest
        .modules
        .iter()
        .map(|module| module.path.clone())
        .collect();
    threads::run(thread_count, stack_size, &modules, body)
}

fn run_callbacks(guest: &mut GuestThread, hooks: &SyntheticHooks) -> Result<(), RuntimeError> {
    for address in &hooks.tls_callbacks {
        call_guest(*address)?;
        guest
            .trace
            .push(format!("thread:{}:tls:{address:#x}", guest.id));
    }
    Ok(())
}

fn fixture_args(thread: usize) -> NativeArgs {
    NativeArgs::new(
        vec![thread as u64, 2, 3, 5, 7, 11],
        vec![(1.25f64.to_bits() as u128), 2.5f64.to_bits() as u128],
        vec![13, 17],
    )
}

fn value_name(value: Value) -> String {
    match value {
        Value::Integer(value) => value.to_string(),
        Value::Float(value) => value.to_string(),
    }
}
