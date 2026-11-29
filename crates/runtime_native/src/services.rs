//! OS-facing native backend probes.

#[cfg(windows)]
pub mod platform;

use crate::ExceptionClass;
use crate::{NativeProbeReport, ProbeError};

pub fn classify_illegal_instruction(exception_code: u32, code: &[u8]) -> ExceptionClass {
    const ILLEGAL_INSTRUCTION: u32 = 0xC000_001D;
    if exception_code != ILLEGAL_INSTRUCTION {
        return ExceptionClass::NotIllegalInstruction;
    }
    if matches!(code, [0x66 | 0xF2, 0x0F, 0x78 | 0x79, ..]) {
        return ExceptionClass::Sse4aBitfield;
    }
    if matches!(code, [0x0F, 0x01, 0xFA..=0xFD, ..]) {
        return ExceptionClass::AmdOnly;
    }
    ExceptionClass::UnknownIllegalInstruction
}

#[cfg(windows)]
pub fn run_native_probe() -> Result<NativeProbeReport, ProbeError> {
    platform::run()
}

#[cfg(not(windows))]
pub fn run_native_probe() -> Result<NativeProbeReport, ProbeError> {
    Err(ProbeError {
        operation: "native probe",
        os_error: None,
        detail: format!("unsupported host platform {}", std::env::consts::OS),
    })
}
