mod support;

#[test]
fn relro_imports_bind_before_read_only_protection_but_outside_slots_fail() {
    use sha2::{Digest, Sha256};
    let mut files = support::files();
    let mut manifest: relinker::NativeManifest =
        serde_json::from_slice(&files.manifest).expect("manifest");
    let image = files.modules.get_mut("modules/0000.image").expect("image");
    // The fixture's only segment becomes RX, including its relocation slots.
    image[52..56].copy_from_slice(&5u32.to_le_bytes());
    manifest.modules[0].segments[0].flags = 5;
    manifest.modules[0].sha256 = format!("{:x}", Sha256::digest(image));
    files.manifest = manifest.to_json().expect("serialize");
    let mut package = runtime_native::load_package(&files).expect("RELRO load");
    assert_eq!(package.bind_imports(|_| Ok(0x1234)).expect("bind"), 2);
    manifest.imports[0].slot = support::BASE + 0xff9;
    files.manifest = manifest.to_json().expect("serialize");
    assert!(
        runtime_native::load_package(&files)
            .expect_err("slot crosses segment end")
            .to_string()
            .contains("mapped requester segment")
    );
}

#[test]
fn every_import_slot_requires_a_nonzero_library_qualified_target() {
    let mut package = support::package();
    let count = package
        .bind_imports(|import| {
            assert_eq!((&*import.library, &*import.nid), ("libFixture", "NID_HOST"));
            Ok(0x1234_5678)
        })
        .expect("bind imports");
    assert_eq!(count, 2);

    let mut package = support::package();
    let error = package
        .bind_imports(|_| Ok(0))
        .expect_err("zero host target");
    assert!(error.to_string().contains("resolved to zero"));

    let mut package = support::package();
    let error = package
        .bind_imports(|import| {
            Err(runtime_native::RuntimeError::new(
                "unknown import",
                format!("{}:{}", import.library, import.nid),
                "not registered",
            ))
        })
        .expect_err("unknown host target");
    assert!(error.to_string().contains("libFixture:NID_HOST"));
}
