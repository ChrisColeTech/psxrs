mod support;

#[test]
fn every_import_slot_requires_a_nonzero_library_qualified_target() {
    let mut package = support::package();
    let count = package
        .bind_imports(|library, nid| {
            assert_eq!((library, nid), ("libFixture", "NID_HOST"));
            Ok(0x1234_5678)
        })
        .expect("bind imports");
    assert_eq!(count, 2);

    let mut package = support::package();
    let error = package
        .bind_imports(|_, _| Ok(0))
        .expect_err("zero host target");
    assert!(error.to_string().contains("resolved to zero"));

    let mut package = support::package();
    let error = package
        .bind_imports(|library, nid| {
            Err(runtime_native::RuntimeError::new(
                "unknown import",
                format!("{library}:{nid}"),
                "not registered",
            ))
        })
        .expect_err("unknown host target");
    assert!(error.to_string().contains("libFixture:NID_HOST"));
}
