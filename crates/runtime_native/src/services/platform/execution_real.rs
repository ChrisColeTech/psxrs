use super::execution::{Session, ThreadBinding, call_guest_args, verify_stack_limits};
use super::execution_thread_local::ThreadLocalAllocation;
use crate::{LoadedPackage, RawDispatcher, RuntimeError};

const THREAD_LOCAL_BASE: u64 = 0x700_0000_0000;

pub(crate) fn run_thread(
    package: LoadedPackage,
    raw: RawDispatcher,
    registry: os::Registry,
    stack_size: usize,
    startup_boundary: bool,
    graphics: Option<crate::graphics::GraphicsSetup>,
) -> Result<(u64, Vec<String>), RuntimeError> {
    let tls = ThreadLocalAllocation::new(package.thread_local()?, Some(THREAD_LOCAL_BASE))?;
    let tcb = tls.tcb();
    let session = Session::with_graphics(
        &package,
        &raw,
        &registry,
        Some(tcb as u64),
        startup_boundary,
        graphics.as_ref(),
    )?;
    let _binding = ThreadBinding::new(session.tls_slot(), tcb.cast())?;
    session.bind_current(1, tcb as u64);
    verify_stack_limits(stack_size)?;
    let mut trace = vec!["backend:native".to_owned(), "main-thread:ready".to_owned()];
    for address in &package.manifest.runtime.initializers {
        call_guest_args(*address, [0; 6])?;
        trace.push(format!("init:{address:#x}"));
    }
    let name = b"eboot.bin\0";
    let mut params = [0u64; 4];
    params[0] = 1;
    params[1] = name.as_ptr() as u64;
    let address = params.as_ptr() as u64;
    trace.push(format!("entry:{:#x}", package.manifest.runtime.main));
    let status = call_guest_args(
        package.manifest.runtime.main,
        [address, guest_exit as *const () as u64, 0, 0, 0, 0],
    )?;
    if startup_boundary && !session.boundary_hit() {
        return Err(RuntimeError::new(
            "startup boundary",
            "main",
            "entry returned without hitting stop hook",
        ));
    }
    if startup_boundary && let Some(boundary) = &package.manifest.runtime.boundary {
        trace.push(format!(
            "boundary:{}:{:#x}:callsite={:#x}",
            boundary.name, boundary.address, boundary.callsite
        ));
    }
    if !startup_boundary {
        session.finish_current()?;
    }
    Ok((status, trace))
}

extern "sysv64" fn guest_exit(status: u64) -> u64 {
    status
}
