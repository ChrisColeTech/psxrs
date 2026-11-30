use crate::RegistryError;
use crate::startup_time_zone::HostZone;

/// The host's time zone rules as Windows reports them (`GetTimeZoneInformation`): the fields the
/// C runtime's `_tzset` reads.
#[cfg(windows)]
pub(crate) fn host_zone() -> Result<HostZone, RegistryError> {
    use windows_sys::Win32::System::Time::{
        GetTimeZoneInformation, TIME_ZONE_ID_INVALID, TIME_ZONE_INFORMATION,
    };
    // SAFETY: TIME_ZONE_INFORMATION is plain data (integers and arrays); all zero is valid.
    let mut info: TIME_ZONE_INFORMATION = unsafe { std::mem::zeroed() };
    // SAFETY: `info` is a valid, writable TIME_ZONE_INFORMATION for the call's duration.
    if unsafe { GetTimeZoneInformation(&mut info) } == TIME_ZONE_ID_INVALID {
        return Err(RegistryError::new(
            "gettimeofday",
            "GetTimeZoneInformation",
            std::io::Error::last_os_error().to_string(),
        ));
    }
    Ok(HostZone {
        bias: info.Bias,
        standard_month: info.StandardDate.wMonth,
        standard_bias: info.StandardBias,
        daylight_month: info.DaylightDate.wMonth,
        daylight_bias: info.DaylightBias,
    })
}

#[cfg(not(windows))]
pub(crate) fn host_zone() -> Result<HostZone, RegistryError> {
    Err(RegistryError::new(
        "gettimeofday",
        "host time zone",
        "only the Windows host zone reader exists",
    ))
}

pub(crate) fn tsc_frequency() -> Result<u64, RegistryError> {
    let maximum = std::arch::x86_64::__cpuid(0).eax;
    if maximum < 0x15 {
        return Err(RegistryError::new(
            "sceKernelGetTscFrequency",
            "CPUID.15H",
            "host does not enumerate TSC frequency",
        ));
    }
    let leaf = std::arch::x86_64::__cpuid(0x15);
    if leaf.eax == 0 || leaf.ebx == 0 || leaf.ecx == 0 {
        return Err(RegistryError::new(
            "sceKernelGetTscFrequency",
            "CPUID.15H",
            "host returned an incomplete TSC ratio",
        ));
    }
    Ok(u64::from(leaf.ecx) * u64::from(leaf.ebx) / u64::from(leaf.eax))
}
