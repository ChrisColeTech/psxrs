//! Words and phrases the package crate prints through `Error` (docs/00: words live in constants).

/// The reason a fake-key decrypt fails: the package is a retail package.
pub const RETAIL_PACKAGE: &str = "retail package: the fake-package keys do not open it";

/// Field names the key chain errors name.
pub const FIELD_KEYSET: &str = "fake-package keyset";
pub const FIELD_DK3: &str = "dk3 (entry 0x10 keys)";
pub const FIELD_IMAGE_KEY: &str = "image key (entry 0x20)";
