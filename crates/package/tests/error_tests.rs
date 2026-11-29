//! The error contract (docs/00): a failure the user sees names the file, the offset and the field,
//! and the retail refusal says the package is retail.

use psxrs_package::model::error::Reason;
use psxrs_package::{Error, constants, crypto};

#[test]
fn display_names_file_offset_field_and_reason() {
    let error = Error::new("D:\\games\\x.pkg", 0xA80370, "pfs seed", Reason::Truncated);
    let text = error.to_string();
    assert!(
        text.starts_with("D:\\games\\x.pkg: at 0xa80370, field pfs seed: "),
        "got: {text}"
    );
    assert!(text.contains("file ends inside this field"), "got: {text}");
}

#[test]
fn bad_magic_prints_both_magics_in_hex() {
    let error = Error::new(
        "x.pkg",
        0,
        "magic",
        Reason::BadMagic {
            expected: constants::TITLE_DATA_MAGIC,
            found: constants::ELF_MAGIC,
        },
    );
    let text = error.to_string();
    assert!(text.contains("expected 7F434E54"), "got: {text}");
    assert!(text.contains("found 7F454C46"), "got: {text}");
}

#[test]
fn the_retail_refusal_names_the_package_as_retail() {
    let error = crypto::keys::retail_error("D:\\games\\retail.pkg", 0x2A80, "dk3");
    let text = error.to_string();
    assert!(text.contains("retail package"), "got: {text}");
    assert!(text.contains("dk3"), "got: {text}");
    assert_eq!(
        error.reason,
        Reason::Unsupported("retail package: the fake-package keys do not open it")
    );
}

#[test]
fn an_unsupported_reason_says_what() {
    let error = Error::new(
        "x.pkg",
        0x10,
        "entry keys",
        Reason::Unsupported("PS5 packages"),
    );
    assert!(error.to_string().contains("PS5 packages"));
}

#[test]
fn errors_compare_and_clone_by_value() {
    let first = Error::new("a", 1, "f", Reason::NotASource);
    let second = first.clone();
    assert_eq!(first, second);
    assert_ne!(
        first,
        Error::new("a", 2, "f", Reason::NotASource),
        "a different offset is a different error"
    );
}
