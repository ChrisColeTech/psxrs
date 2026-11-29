//! Measured SysV leaf RSP and Windows exception-frame overlap evidence.

use super::memory::Executable;
use crate::constants::{RED_ZONE_BYTES, SYNTHETIC_EXCEPTION_FRAME_BYTES};
use crate::{AddressRange, ProbeError, RedZoneReport};

fn overlaps(left: AddressRange, right: AddressRange) -> bool {
    left.start < right.start + right.size as u64 && right.start < left.start + left.size as u64
}

pub fn probe() -> Result<RedZoneReport, ProbeError> {
    #[rustfmt::skip]
    let leaf = [
        0x48, 0xB9, 0xBE, 0xBA, 0xFE, 0xCA, 0x17, 0x5A, 0xDE, 0xC0,
        0x48, 0x89, 0x4C, 0x24, 0xF8, // mov [rsp-8], rcx: a red-zone spill
        0x48, 0x89, 0xE0,             // mov rax, rsp
        0xC3,
    ];
    let executable = Executable::new(&leaf)?;
    // SAFETY: executable contains a no-argument SysV64 leaf returning its entry RSP.
    let function: extern "sysv64" fn() -> u64 =
        unsafe { std::mem::transmute(executable.pointer()) };
    let guest_rsp = function();
    let red_zone = AddressRange {
        start: guest_rsp - RED_ZONE_BYTES,
        size: RED_ZONE_BYTES as usize,
    };
    let exception_frame = AddressRange {
        start: guest_rsp - SYNTHETIC_EXCEPTION_FRAME_BYTES,
        size: SYNTHETIC_EXCEPTION_FRAME_BYTES as usize,
    };
    let lowered_rsp = guest_rsp - RED_ZONE_BYTES;
    let transformed_slot_address = lowered_rsp + (RED_ZONE_BYTES - 8);
    let lowered_frame = AddressRange {
        start: lowered_rsp - SYNTHETIC_EXCEPTION_FRAME_BYTES,
        size: SYNTHETIC_EXCEPTION_FRAME_BYTES as usize,
    };
    Ok(RedZoneReport {
        leaf_address: executable.address(),
        guest_rsp,
        red_zone,
        exception_frame,
        overlaps_before: overlaps(red_zone, exception_frame),
        lowered_rsp,
        transformed_slot_address,
        overlaps_after: transformed_slot_address >= lowered_frame.start
            && transformed_slot_address < lowered_rsp,
    })
}
