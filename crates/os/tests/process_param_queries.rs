#![allow(clippy::expect_used)]

mod support;

use support::{fixture_memory, fixture_registry, query};

const GET_PROC_PARAM: &str = "959qrazPIrg";

/// The mapped process-parameter address comes back unchanged, whatever the arguments.
#[test]
fn process_parameters_report_the_mapped_address() {
    let mut registry = fixture_registry();
    os::register_process_parameters(&mut registry, Some(0x1_407f_4000)).expect("register");
    let memory = fixture_memory(0x10);
    let result = query(&registry, "libkernel", GET_PROC_PARAM, vec![7, 8], &memory);
    assert_eq!(result, 0x1_407f_4000);
}

/// A process without a `PT_SCE_PROC_PARAM` segment reports a null pointer.
#[test]
fn a_process_without_parameters_reports_null() {
    let mut registry = fixture_registry();
    os::register_process_parameters(&mut registry, None).expect("register");
    let memory = fixture_memory(0x10);
    assert_eq!(
        query(&registry, "libkernel", GET_PROC_PARAM, Vec::new(), &memory),
        0
    );
}
