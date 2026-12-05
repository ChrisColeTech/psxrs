#![allow(clippy::expect_used)]

//! The NpManager calls GTA VI adds, for a signed-out user (rps5e `np_manager.rs`): the country
//! code cleared, reachability and the account's age through a request, and the reachability
//! and premium callbacks kept and never called.

mod support;

use support::{fixture_memory, fixture_registry, query};

const NP: &str = "libSceNpManager";
const CREATE: &str = "GpLQDNKICac";
const COUNTRY: &str = "JT+t00a3TxA";
const REACHABILITY: &str = "KfGZg2y73oM";
const AGE: &str = "+4DegjBqV1g";
const REGISTER_REACHABILITY: &str = "hw5KNqAAels";
const UNREGISTER_REACHABILITY: &str = "cRILAEvn+9M";
const REGISTER_PREMIUM: &str = "+yqjab2fUJA";
const UNREGISTER_PREMIUM: &str = "-Rjp3-YViXc";
const USER: u64 = 0x1000_0000;
const INVALID_ARGUMENT: u64 = 0x8055_0003;
const SIGNED_OUT: u64 = 0x8055_0006;

#[test]
fn a_signed_out_user_has_no_country_age_or_reachability() {
    let (registry, memory) = (fixture_registry(), fixture_memory(0x40));
    memory.lock().expect("memory").fill(0xff);
    let call = |nid, integers| query(&registry, NP, nid, integers, &memory);
    assert_eq!(call(COUNTRY, vec![USER, 0]), INVALID_ARGUMENT);
    assert_eq!(call(COUNTRY, vec![USER, 0x1000]), SIGNED_OUT);
    let request = call(CREATE, vec![]);
    assert_eq!(call(REACHABILITY, vec![request, USER]), SIGNED_OUT);
    let request = call(CREATE, vec![]);
    assert_eq!(call(AGE, vec![request, USER, 0]), INVALID_ARGUMENT);
    assert_eq!(call(AGE, vec![request, USER, 0x1010]), SIGNED_OUT);
    let memory = memory.lock().expect("memory");
    assert_eq!(memory[..5], [0, 0, 0, 0, 0xff], "the country code");
    assert_eq!(memory[0x10..0x12], [0, 0xff], "the age");
}

#[test]
fn the_callbacks_are_kept_and_never_called() {
    let (registry, memory) = (fixture_registry(), fixture_memory(0x10));
    let call = |nid, integers| query(&registry, NP, nid, integers, &memory);
    assert_eq!(call(UNREGISTER_REACHABILITY, vec![]), 0x8055_0009);
    assert_eq!(call(REGISTER_REACHABILITY, vec![0, 1]), INVALID_ARGUMENT);
    assert_eq!(call(REGISTER_REACHABILITY, vec![0x4000, 1]), 0);
    assert_eq!(call(REGISTER_REACHABILITY, vec![0x4000, 1]), 0x8055_0008);
    assert_eq!(call(UNREGISTER_REACHABILITY, vec![]), 0);
    assert_eq!(call(REGISTER_PREMIUM, vec![0, 1]), INVALID_ARGUMENT);
    assert_eq!(call(REGISTER_PREMIUM, vec![0x4000, 1]), 0);
    assert_eq!(call(UNREGISTER_PREMIUM, vec![]), 0);
}
