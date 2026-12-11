use super::*;

fn name() -> RecordName {
    RecordName {
        kind: 1,
        version: [3; 32],
        key: key_of(&[b"program", b"state"]),
    }
}

#[test]
fn a_record_gives_back_its_payload() {
    let bytes = wrap(&name(), b"payload");
    assert_eq!(unwrap(&name(), &bytes).unwrap(), b"payload");
    assert_eq!(name_of(&bytes).unwrap(), name());
}

#[test]
fn another_key_version_or_kind_is_refused() {
    let bytes = wrap(&name(), b"payload");
    let other_key = RecordName {
        key: key_of(&[b"program", b"other"]),
        ..name()
    };
    assert_eq!(
        unwrap(&other_key, &bytes).unwrap_err(),
        "made for another key"
    );
    let other_version = RecordName {
        version: [4; 32],
        ..name()
    };
    let error = unwrap(&other_version, &bytes).unwrap_err();
    assert_eq!(error, "made by another translator version");
    let other_kind = RecordName { kind: 2, ..name() };
    assert!(unwrap(&other_kind, &bytes).is_err());
}

#[test]
fn key_parts_are_not_run_together() {
    assert_ne!(key_of(&[b"ab", b"c"]), key_of(&[b"a", b"bc"]));
}

#[test]
fn a_cut_or_changed_record_is_refused() {
    let bytes = wrap(&name(), b"payload");
    let cut = &bytes[..bytes.len() - 1];
    assert!(unwrap(&name(), cut).unwrap_err().contains("cut short"));
    assert!(
        unwrap(&name(), &bytes[..20])
            .unwrap_err()
            .contains("header")
    );
    let mut flipped = bytes.clone();
    *flipped.last_mut().unwrap() ^= 1;
    let error = unwrap(&name(), &flipped).unwrap_err();
    assert_eq!(error, "its payload does not match its hash");
    let mut magic = bytes.clone();
    magic[0] = b'X';
    assert!(unwrap(&name(), &magic).unwrap_err().contains("magic"));
    let mut layout = bytes;
    layout[8] = 9;
    assert!(unwrap(&name(), &layout).unwrap_err().contains("layout 9"));
}
