#![allow(clippy::expect_used)]

//! Exports read from a real system file: an address inside ntdll's wait call is named by it
//! (or by its `Zw` alias, which has the same address), and a file that isn't a PE gives none.

use super::Exports;

#[cfg(windows)]
#[test]
fn ntdll_names_its_wait_call() {
    let bytes = std::fs::read(r"C:\Windows\System32\ntdll.dll").expect("ntdll");
    let exports = Exports::read(&bytes);
    let (_, rva) = exports
        .0
        .iter()
        .map(|(rva, name)| (name.as_str(), *rva))
        .find(|(name, _)| *name == "NtWaitForSingleObject")
        .expect("NtWaitForSingleObject is exported");
    let (index, past) = exports.at(rva + 3).expect("inside it");
    assert_eq!(past, 3);
    let name = exports.name(index);
    assert!(name.ends_with("WaitForSingleObject"), "{name}");
}

#[test]
fn a_file_that_is_not_a_pe_has_no_exports() {
    let exports = Exports::read(b"not a portable executable at all, just some bytes here");
    assert_eq!(exports.at(0x1000), None);
}
