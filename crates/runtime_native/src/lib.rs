//! Windows probe boundary for the secondary native backend.

pub mod constants;
pub mod model;
pub mod services;

pub use model::{
    AbiReport, AddressRange, ExceptionClass, NativeProbeReport, ProbeError, RedZoneReport,
    ReservationReport, TlsReport, VehReport,
};
pub use services::{classify_illegal_instruction, classify_manifest_fallback, run_native_probe};
