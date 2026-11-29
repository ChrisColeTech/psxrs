//! Developer executable for the opt-in Windows native backend probes.

use psxrs_runtime_native::run_native_probe;
use std::process::ExitCode;

fn main() -> ExitCode {
    let report = match run_native_probe() {
        Ok(report) => report,
        Err(error) => {
            eprintln!("native-probe error: {error}");
            return ExitCode::FAILURE;
        }
    };
    for reservation in &report.reservations {
        println!(
            "reservation {} requested={:#x}+{:#x} reserved={} occupied={} error={:?} released={}",
            reservation.name,
            reservation.requested.start,
            reservation.requested.size,
            reservation
                .reserved_at
                .map_or_else(|| "none".to_owned(), |address| format!("{address:#x}")),
            reservation.occupied.map_or_else(
                || "none".to_owned(),
                |range| format!("{:#x}+{:#x}", range.start, range.size)
            ),
            reservation.os_error,
            reservation.released
        );
    }
    println!(
        "abi thunk={:#x} result={:#x} expected={:#x} integer={} xmm={} stack={} shadow={} saved={}",
        report.abi.thunk_address,
        report.abi.guest_result,
        report.abi.expected_result,
        report.abi.integer_arguments,
        report.abi.xmm_arguments,
        report.abi.stack_arguments,
        report.abi.shadow_space_bytes,
        report.abi.sysv_callee_saved_preserved
    );
    println!(
        "tls slot={} tcb={:#x} offset={:#x} value={:#x} expected={:#x}",
        report.tls.slot,
        report.tls.tcb_address,
        report.tls.field_offset,
        report.tls.value,
        report.tls.expected
    );
    println!(
        "red-zone leaf={:#x} rsp={:#x} frame={:#x}+{:#x} before={} lowered-rsp={:#x} slot={:#x} after={}",
        report.red_zone.leaf_address,
        report.red_zone.guest_rsp,
        report.red_zone.exception_frame.start,
        report.red_zone.exception_frame.size,
        report.red_zone.overlaps_before,
        report.red_zone.lowered_rsp,
        report.red_zone.transformed_slot_address,
        report.red_zone.overlaps_after
    );
    println!(
        "veh installed={} class={:?} removed={}",
        report.veh.installed, report.veh.synthetic_class, report.veh.removed
    );
    let passed = report
        .reservations
        .iter()
        .all(|item| item.reserved_at == Some(item.requested.start) && item.released)
        && report.abi.guest_result == report.abi.expected_result
        && report.tls.value == report.tls.expected
        && report.red_zone.overlaps_before
        && !report.red_zone.overlaps_after
        && report.veh.installed
        && report.veh.removed;
    if passed {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}
