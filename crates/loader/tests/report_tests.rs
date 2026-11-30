use loader::model::{CensusReport, Counts, Generation, PatchCounts};

#[test]
fn machine_report_has_a_stable_schema_and_fields() {
    let report = CensusReport {
        schema: 4,
        console: Generation::Ps5,
        title: "Fixture".to_string(),
        title_id: "PPSA00001".to_string(),
        executables: Vec::new(),
        unresolved: Vec::new(),
        missing: Vec::new(),
        unknown_library_ids: 0,
        totals: Counts::default(),
        patches: PatchCounts::default(),
    };
    let json = report.to_json().expect("serialize");
    assert!(json.contains("\"schema\": 4"));
    assert!(json.contains("\"console\": \"ps5\""));
    assert!(json.contains("\"unknown_executable_bytes\": 0"));
    assert!(json.contains("\"red_zone_leaves\": 0"));
    assert!(json.contains("\"resumable_functions\": 0"));
    assert!(json.contains("\"missing\": []"));
}
