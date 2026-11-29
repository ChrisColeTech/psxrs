//! The retail refusal on a synthetic package: garbage key blobs cannot RSA-unpad, and the error
//! must name the package as a retail package instead of guessing (docs/00 §3, docs/01 §2 P4).

use std::path::Path;

use psxrs_package::model::error::Reason;
use psxrs_package::services::Pkg4;

const FILE: &str = "retail-shape.pkg";

fn put32(bytes: &mut [u8], at: u64, value: u32) {
    bytes[at as usize..at as usize + 4].copy_from_slice(&value.to_be_bytes());
}

fn put64(bytes: &mut [u8], at: u64, value: u64) {
    bytes[at as usize..at as usize + 8].copy_from_slice(&value.to_be_bytes());
}

fn entry_row(id: u32, offset: u32, size: u32) -> [u8; 32] {
    let mut row = [0u8; 32];
    row[0..4].copy_from_slice(&id.to_be_bytes());
    row[16..20].copy_from_slice(&offset.to_be_bytes());
    row[20..24].copy_from_slice(&size.to_be_bytes());
    row
}

/// A minimal `\x7FCNT` package whose key blobs are garbage: the shape opens like a fake package
/// but no fake keyset can decrypt it.
fn retail_shaped_pkg(dir: &Path) -> std::io::Result<std::path::PathBuf> {
    let mut bytes = vec![0u8; 0x3100];
    bytes[0..4].copy_from_slice(&psxrs_package::constants::TITLE_DATA_MAGIC);
    put32(&mut bytes, 0x0C, 2);
    put32(&mut bytes, 0x10, 2);
    put32(&mut bytes, 0x18, 0x1000);
    put64(&mut bytes, 0x20, 0x2000);
    put64(&mut bytes, 0x30, 0);
    put64(&mut bytes, 0x410, 0x3100); // pfs image offset; the chain fails before reading it
    put64(&mut bytes, 0x430, 0x3100); // pkg size equals the file length
    bytes[0x40..0x64].copy_from_slice(b"UP1023-CUSA00000_00-0000000000000000");

    // entry table at 0x1000: keys entry, then image-key entry
    bytes[0x1000..0x1020].copy_from_slice(&entry_row(0x10, 0x2000, 0x940));
    bytes[0x1020..0x1040].copy_from_slice(&entry_row(0x20, 0x3000, 0x100));

    // Garbage (nonzero) ciphertexts: unpadding cannot succeed.
    for byte in bytes[0x2000..0x2940].iter_mut() {
        *byte = 0xA5;
    }
    for byte in bytes[0x3000..0x3100].iter_mut() {
        *byte = 0x5A;
    }

    let path = dir.join(FILE);
    std::fs::write(&path, bytes)?;
    Ok(path)
}

#[test]
fn garbage_keys_are_refused_as_a_retail_package_by_name() {
    let dir = std::env::temp_dir().join("psxrs-pkg4-retail-test");
    std::fs::create_dir_all(&dir).expect("temp dir");
    let path = retail_shaped_pkg(&dir).expect("writes");

    let error = match Pkg4::open(&path) {
        Ok(_) => panic!("a retail-shaped package must not open"),
        Err(error) => error,
    };
    let text = error.to_string();
    assert!(text.contains(FILE), "the error names the file: {text}");
    assert!(text.contains("retail package"), "refused by name: {text}");
    assert_eq!(
        error.reason,
        Reason::Unsupported("retail package: the fake-package keys do not open it")
    );

    let _ = std::fs::remove_file(&path);
    let _ = std::fs::remove_dir(&dir);
}
