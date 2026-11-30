use crate::RegistryError;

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
