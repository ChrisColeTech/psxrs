//! Portable native-probe report types.

use std::fmt;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AddressRange {
    pub start: u64,
    pub size: usize,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ReservationReport {
    pub name: &'static str,
    pub requested: AddressRange,
    pub reserved_at: Option<u64>,
    pub occupied: Option<AddressRange>,
    pub os_error: Option<u32>,
    pub released: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AbiReport {
    pub guest_result: u64,
    pub expected_result: u64,
    pub thunk_address: u64,
    pub integer_arguments: usize,
    pub xmm_arguments: usize,
    pub stack_arguments: usize,
    pub shadow_space_bytes: usize,
    pub sysv_callee_saved_preserved: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TlsReport {
    pub slot: u32,
    pub tcb_address: u64,
    pub field_offset: usize,
    pub value: u64,
    pub expected: u64,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RedZoneReport {
    pub leaf_address: u64,
    pub guest_rsp: u64,
    pub red_zone: AddressRange,
    pub exception_frame: AddressRange,
    pub overlaps_before: bool,
    pub lowered_rsp: u64,
    pub transformed_slot_address: u64,
    pub overlaps_after: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ExceptionClass {
    Sse4aBitfield,
    AmdOnly,
    UnknownIllegalInstruction,
    NotIllegalInstruction,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct VehReport {
    pub installed: bool,
    pub removed: bool,
    pub synthetic_class: ExceptionClass,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NativeProbeReport {
    pub reservations: Vec<ReservationReport>,
    pub abi: AbiReport,
    pub tls: TlsReport,
    pub red_zone: RedZoneReport,
    pub veh: VehReport,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ProbeError {
    pub operation: &'static str,
    pub os_error: Option<u32>,
    pub detail: String,
}

impl fmt::Display for ProbeError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.os_error {
            Some(code) => write!(
                formatter,
                "{}: {} (Windows error {code})",
                self.operation, self.detail
            ),
            None => write!(formatter, "{}: {}", self.operation, self.detail),
        }
    }
}

impl std::error::Error for ProbeError {}
