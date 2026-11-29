#[cfg(windows)]
#[test]
fn opt_in_windows_probe_cleans_up_and_matches_every_boundary() {
    if std::env::var_os(psxrs_runtime_native::constants::PROBE_ENV).is_none() {
        return;
    }
    let report = psxrs_runtime_native::run_native_probe().expect("Windows probes run");
    for reservation in &report.reservations {
        eprintln!(
            "{}: requested {:#x}+{:#x}, reserved {:?}, occupied {:?}, error {:?}, released {}",
            reservation.name,
            reservation.requested.start,
            reservation.requested.size,
            reservation.reserved_at,
            reservation.occupied,
            reservation.os_error,
            reservation.released
        );
        assert_eq!(reservation.reserved_at, Some(reservation.requested.start));
        assert!(reservation.released);
    }
    eprintln!("ABI: {:#x?}", report.abi);
    eprintln!("TLS: {:#x?}", report.tls);
    eprintln!("red-zone: {:#x?}", report.red_zone);
    eprintln!("VEH: {:?}", report.veh);
    assert_eq!(report.abi.guest_result, report.abi.expected_result);
    assert!(report.abi.sysv_callee_saved_preserved);
    assert_eq!(report.abi.shadow_space_bytes, 32);
    assert_eq!(report.tls.value, report.tls.expected);
    assert!(report.red_zone.overlaps_before);
    assert!(!report.red_zone.overlaps_after);
    assert!(report.veh.installed && report.veh.removed);
    let repeated = psxrs_runtime_native::run_native_probe().expect("resources were released");
    assert!(
        repeated
            .reservations
            .iter()
            .all(|item| item.reserved_at == Some(item.requested.start) && item.released)
    );
    assert!(repeated.veh.installed && repeated.veh.removed);
}

#[cfg(not(windows))]
#[test]
fn windows_probe_is_not_run_on_other_platforms() {
    assert!(std::env::var_os(psxrs_runtime_native::constants::PROBE_ENV).is_none());
}
