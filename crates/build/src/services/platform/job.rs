//! Puts `psxrs-build` in a job object so every compiler it starts is confined with it: the job kills
//! all of them when `psxrs-build` exits for any reason (a kill by PID included), and, when asked,
//! holds every process in it at Below Normal priority so the desktop stays responsive.
//!
//! The job handle is deliberately never closed: closing it would kill this process. The kernel closes
//! it at exit, which is exactly when the remaining compilers must stop.

#[cfg(windows)]
pub fn confine_children(below_normal: bool) -> Result<(), String> {
    use windows_sys::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
        JOB_OBJECT_LIMIT_PRIORITY_CLASS, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
        JobObjectExtendedLimitInformation, SetInformationJobObject,
    };
    use windows_sys::Win32::System::Threading::{BELOW_NORMAL_PRIORITY_CLASS, GetCurrentProcess};

    // SAFETY: both arguments may be null (default security, unnamed job); the result is checked.
    let job = unsafe { CreateJobObjectW(std::ptr::null(), std::ptr::null()) };
    if job.is_null() {
        return Err(format!(
            "CreateJobObjectW: {}",
            std::io::Error::last_os_error()
        ));
    }
    // SAFETY: JOBOBJECT_EXTENDED_LIMIT_INFORMATION is plain data; all-zero is a valid empty limit.
    let mut limits: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = unsafe { std::mem::zeroed() };
    limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
    if below_normal {
        limits.BasicLimitInformation.LimitFlags |= JOB_OBJECT_LIMIT_PRIORITY_CLASS;
        limits.BasicLimitInformation.PriorityClass = BELOW_NORMAL_PRIORITY_CLASS;
    }
    let size = std::mem::size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32;
    // SAFETY: `job` is the live handle created above; `limits` is valid for `size` bytes.
    let set = unsafe {
        SetInformationJobObject(
            job,
            JobObjectExtendedLimitInformation,
            (&raw const limits).cast(),
            size,
        )
    };
    if set == 0 {
        return Err(format!(
            "SetInformationJobObject: {}",
            std::io::Error::last_os_error()
        ));
    }
    // SAFETY: `job` is live and GetCurrentProcess returns this process's pseudo-handle.
    let assigned = unsafe { AssignProcessToJobObject(job, GetCurrentProcess()) };
    if assigned == 0 {
        return Err(format!(
            "AssignProcessToJobObject: {}",
            std::io::Error::last_os_error()
        ));
    }
    Ok(())
}

#[cfg(not(windows))]
pub fn confine_children(_below_normal: bool) -> Result<(), String> {
    Err("compiler confinement is implemented for Windows only".to_owned())
}
