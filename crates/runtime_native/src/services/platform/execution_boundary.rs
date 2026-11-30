use std::sync::atomic::{AtomicBool, Ordering};

use windows_sys::Win32::System::Diagnostics::Debug::{CONTEXT, EXCEPTION_RECORD};

pub(crate) fn dispatch(
    record: *mut EXCEPTION_RECORD,
    context: *mut CONTEXT,
    boundary: Option<u64>,
    hit: &AtomicBool,
) -> Result<(), ()> {
    // SAFETY: Windows keeps the exception record live during this callback.
    let address = unsafe { (*record).ExceptionAddress as u64 };
    if boundary != Some(address) {
        return Err(());
    }
    hit.store(true, Ordering::SeqCst);
    // SAFETY: the proven entry prologue saves padding, RBX, R14, R15 and RBP before this callsite.
    unsafe {
        let stack = (*context).Rsp as *const u64;
        (*context).Rax = 0;
        (*context).Rbx = *stack.add(1);
        (*context).R14 = *stack.add(2);
        (*context).R15 = *stack.add(3);
        (*context).Rbp = *stack.add(4);
        (*context).Rip = *stack.add(5);
        (*context).Rsp += 48;
    }
    Ok(())
}
