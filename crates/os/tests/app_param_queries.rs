#![allow(clippy::expect_used)]

mod support;

use support::{fixture_memory, fixture_registry, query};

const GET_INT: &str = "99b82IKXpH4";
const PARAMETER: u64 = 0x80d9_0002;
const OUT: u64 = 0x1000;

/// A `param.sfo` with TITLE, TITLE_ID and one integer entry, `USER_DEFINED_PARAM_2` = 0x1234.
fn param_sfo() -> Vec<u8> {
    let entries: [(&str, u16, &[u8]); 3] = [
        ("TITLE", 0x0204, b"Fixture\0"),
        ("TITLE_ID", 0x0204, b"CUSA00001\0"),
        ("USER_DEFINED_PARAM_2", 0x0404, &[0x34, 0x12, 0, 0]),
    ];
    let (mut keys, mut values, mut index) = (Vec::new(), Vec::new(), Vec::new());
    for (key, format, value) in entries {
        index.extend_from_slice(&(keys.len() as u16).to_le_bytes());
        index.extend_from_slice(&format.to_le_bytes());
        index.extend_from_slice(&(value.len() as u32).to_le_bytes());
        index.extend_from_slice(&(value.len() as u32).to_le_bytes());
        index.extend_from_slice(&(values.len() as u32).to_le_bytes());
        keys.extend_from_slice(key.as_bytes());
        keys.push(0);
        values.extend_from_slice(value);
    }
    let key_table = 0x14 + index.len() as u32;
    let mut out = vec![0x00, 0x50, 0x53, 0x46, 0x01, 0x01, 0x00, 0x00];
    out.extend_from_slice(&key_table.to_le_bytes());
    out.extend_from_slice(&(key_table + keys.len() as u32).to_le_bytes());
    out.extend_from_slice(&(entries.len() as u32).to_le_bytes());
    out.extend(index);
    out.extend(keys);
    out.extend(values);
    out
}

/// Id 0 is the full-application SKU flag; ids 1-4 read the title's integers (0 when undefined);
/// other ids and a null output are the parameter error and write nothing.
#[test]
fn application_parameters_come_from_param_sfo() {
    let root = std::env::temp_dir().join(format!("psxrs-app-param-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("sce_sys")).expect("folder");
    std::fs::write(root.join("sce_sys/param.sfo"), param_sfo()).expect("param.sfo");
    let mut registry = fixture_registry();
    os::register_app_parameters(&mut registry, os::Vfs::new(root.clone())).expect("register");
    let memory = fixture_memory(0x20);
    let value = |id: u64| {
        memory.lock().expect("memory")[..4].copy_from_slice(&[0xaa; 4]);
        let result = query(
            &registry,
            "libSceAppContent",
            GET_INT,
            vec![id, OUT],
            &memory,
        );
        let bytes: [u8; 4] = memory.lock().expect("memory")[..4]
            .try_into()
            .expect("four");
        (result, u32::from_le_bytes(bytes))
    };
    assert_eq!(value(0), (0, 3));
    assert_eq!(value(1), (0, 0));
    assert_eq!(value(2), (0, 0x1234));
    assert_eq!(value(4), (0, 0));
    assert_eq!(value(5), (PARAMETER, 0xaaaa_aaaa));
    let null = query(&registry, "libSceAppContent", GET_INT, vec![1, 0], &memory);
    assert_eq!(null, PARAMETER);
    let _ = std::fs::remove_dir_all(root);
}

/// A PS5 title has `param.json`: GTA VI's `userDefinedParam1` is 266768.
#[test]
fn a_ps5_title_has_them_in_param_json() {
    let root = std::env::temp_dir().join(format!("psxrs-app-json-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("sce_sys")).expect("folder");
    let json = r#"{"titleId": "PPSA38500", "userDefinedParam1": 266768}"#;
    std::fs::write(root.join("sce_sys/param.json"), json).expect("param.json");
    let mut registry = fixture_registry();
    os::register_app_parameters(&mut registry, os::Vfs::new(root.clone())).expect("register");
    let memory = fixture_memory(0x20);
    let call = |id: u64| {
        query(
            &registry,
            "libSceAppContent",
            GET_INT,
            vec![id, OUT],
            &memory,
        )
    };
    assert_eq!(call(1), 0);
    assert_eq!(
        memory.lock().expect("memory")[..4],
        266_768u32.to_le_bytes()
    );
    assert_eq!(call(3), 0);
    assert_eq!(memory.lock().expect("memory")[..4], [0; 4], "none defined");
    let _ = std::fs::remove_dir_all(root);
}
