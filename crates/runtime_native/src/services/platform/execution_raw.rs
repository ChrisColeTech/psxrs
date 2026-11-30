use std::collections::BTreeMap;

use windows_sys::Win32::System::Diagnostics::Debug::CONTEXT;

use crate::{NativeArgs, RawDispatcher, Value};

pub(crate) fn dispatch(
    context: *mut CONTEXT,
    sites: &BTreeMap<u64, (usize, String)>,
    raw: &RawDispatcher,
) -> Result<(), ()> {
    // SAFETY: context is non-null and live for the active handler callback.
    let (rip, number, registers) = unsafe {
        (
            (*context).Rip,
            (*context).Rax,
            [
                (*context).Rdi,
                (*context).Rsi,
                (*context).Rdx,
                (*context).Rcx,
                (*context).R8,
                (*context).R9,
            ],
        )
    };
    let (size, trap) = sites.get(&rip).ok_or(())?;
    let args = NativeArgs::new(registers.to_vec(), Vec::new(), Vec::new());
    let Value::Integer(result) = raw.call(trap, number, &args).map_err(|_| ())? else {
        return Err(());
    };
    // SAFETY: updates the supplied guest context to resume after the declared patch site.
    unsafe {
        (*context).Rax = result;
        (*context).Rip += *size as u64;
    }
    Ok(())
}
