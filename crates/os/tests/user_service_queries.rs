#![allow(clippy::expect_used)]

mod support;

use support::{fixture_memory, fixture_registry, query};

#[test]
fn user_service_initialize_reads_params_and_accepts_null() {
    let registry = fixture_registry();
    let memory = fixture_memory(256);
    let signed = (-2i32).to_le_bytes();
    memory.lock().expect("params memory")[0x20..0x24].copy_from_slice(&signed);
    assert_eq!(
        query(
            &registry,
            "libSceUserService",
            "j3YMu1MVNNo",
            vec![0x1020],
            &memory
        ),
        0
    );
    assert_eq!(
        query(
            &registry,
            "libSceUserService",
            "j3YMu1MVNNo",
            vec![0x1020],
            &memory
        ),
        0
    );
    assert_eq!(
        query(
            &registry,
            "libSceUserService",
            "j3YMu1MVNNo",
            vec![0],
            &memory
        ),
        0
    );
    assert_eq!(
        query(
            &registry,
            "libSceUserService",
            "j3YMu1MVNNo",
            vec![0x90000],
            &memory
        ),
        0x8096_0005
    );
}

#[test]
fn user_service_get_initial_user_writes_the_reference_user_and_refuses_null() {
    let registry = fixture_registry();
    let memory = fixture_memory(256);
    assert_eq!(
        query(
            &registry,
            "libSceUserService",
            "CdWp0oHWGr0",
            vec![0x1020],
            &memory
        ),
        0
    );
    assert_eq!(
        &memory.lock().expect("user memory")[0x20..0x24],
        &0x1000_0000u32.to_le_bytes()
    );
    assert_eq!(
        query(
            &registry,
            "libSceUserService",
            "CdWp0oHWGr0",
            vec![0],
            &memory
        ),
        0x8096_0005
    );
}

#[test]
fn user_service_login_user_id_list_writes_the_initial_user_and_invalid_slots() {
    let registry = fixture_registry();
    let memory = fixture_memory(256);
    assert_eq!(
        query(
            &registry,
            "libSceUserService",
            "fPhymKNvK-A",
            vec![0x1020],
            &memory
        ),
        0
    );
    assert_eq!(
        &memory.lock().expect("list memory")[0x20..0x30],
        &expected_user_list()
    );
    assert_eq!(
        query(
            &registry,
            "libSceUserService",
            "fPhymKNvK-A",
            vec![0],
            &memory
        ),
        0x8096_0005
    );
}

fn expected_user_list() -> [u8; 16] {
    let mut list = [0xff_u8; 16];
    list[..4].copy_from_slice(&0x1000_0000u32.to_le_bytes());
    list
}
