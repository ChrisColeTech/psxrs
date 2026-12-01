#![allow(clippy::expect_used)]

mod support;

use support::{fixture_memory, fixture_registry, query};

#[test]
fn common_dialog_initialize_is_once_and_reports_already_initialized() {
    let registry = fixture_registry();
    let memory = fixture_memory(256);
    assert_eq!(
        query(
            &registry,
            "libSceCommonDialog",
            "uoUpLGNkygk",
            vec![],
            &memory
        ),
        0
    );
    assert_eq!(
        query(
            &registry,
            "libSceCommonDialog",
            "uoUpLGNkygk",
            vec![],
            &memory
        ),
        0x80b8_0002
    );
}

#[test]
fn save_data_initialize_models_the_service_without_output() {
    let registry = fixture_registry();
    let memory = fixture_memory(256);
    assert_eq!(
        query(&registry, "libSceSaveData", "ZkZhskCPXFw", vec![], &memory),
        0
    );
    assert_eq!(
        query(
            &registry,
            "libSceSaveData",
            "ZkZhskCPXFw",
            vec![0x1000],
            &memory
        ),
        0
    );
    // Initialize2 and Initialize3 are the same operation (Gravity Rush 2 calls the third).
    for nid in ["l1NmDeDpNGU", "TywrFKCoLGY"] {
        assert_eq!(query(&registry, "libSceSaveData", nid, vec![0], &memory), 0);
        assert!(memory.lock().expect("memory").iter().all(|byte| *byte == 0));
    }
}
