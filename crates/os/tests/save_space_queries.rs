//! A save directory is created only when its blocks fit the host volume.
#![allow(clippy::expect_used)]

#[allow(dead_code)]
mod save_data_fixture;
#[allow(dead_code)]
mod support;

use save_data_fixture::{Fixture, RDWR_CREATE2, RESULT, SAVE};

const INITIALIZE: &str = "ZkZhskCPXFw";
const NO_SPACE: u64 = 0x809f_000a;

/// The fixture asks for 96 blocks (3,145,728 bytes): with a megabyte free, 64 are missing.
#[test]
fn a_new_directory_must_fit_the_host_volume() {
    let short = Fixture::with_free_bytes("short", 1 << 20);
    assert_eq!(short.call(SAVE, INITIALIZE, vec![]), 0);
    assert_eq!(short.mount("SLOT0", RDWR_CREATE2), NO_SPACE);
    assert_eq!(short.peek(RESULT + 16, 8), 64u64.to_le_bytes());
    let user = short.root.join("saves").join("10000000");
    assert!(
        !user.join("CUSA00001").join("SLOT0").exists(),
        "nothing made"
    );

    let exact = Fixture::with_free_bytes("exact", 96 * 32_768);
    assert_eq!(exact.call(SAVE, INITIALIZE, vec![]), 0);
    assert_eq!(exact.mount("SLOT0", RDWR_CREATE2), 0);
}
