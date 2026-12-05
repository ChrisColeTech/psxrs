#![allow(clippy::expect_used)]

mod support;

use std::sync::Arc;

use os::{Backend, Call};
use support::{QueryArgs, fixture_memory, fixture_registry, query};

const LOAD: &str = "g8cM39EUZ6o";
const UNLOAD: &str = "eR2bZFAAU0Q";
const UNLOADED: u64 = 0x805a_1001;

/// Any module of the sourced table loads and unloads by count (0x83 is libScePlayGo, which
/// inFAMOUS loads after reading `playgo.pgm`).
#[test]
fn sourced_modules_load_and_unload_by_count() {
    let registry = fixture_registry();
    let memory = fixture_memory(0x10);
    let call = |nid, id| query(&registry, "libSceSysmodule", nid, vec![id], &memory);
    assert_eq!(call(LOAD, 0x83), 0);
    assert_eq!(call(LOAD, 0x139), 0);
    assert_eq!(call(UNLOAD, 0x83), 0);
    assert_eq!(call(UNLOAD, 0x83), UNLOADED);
    assert_eq!(call(UNLOAD, 0x139), 0);
}

/// The PS5's public ids load too (AnyPS5 `kPublicModuleIds`): GTA VI loads 0x10f at start,
/// which the PS4 table does not have.
#[test]
fn ps5_public_modules_load() {
    const IS_LOADED: &str = "fMP5NHUOaMk";
    let registry = fixture_registry();
    let memory = fixture_memory(0x10);
    let call = |nid, id| query(&registry, "libSceSysmodule", nid, vec![id], &memory);
    assert_eq!(call(IS_LOADED, 0x10f), UNLOADED);
    assert_eq!(call(LOAD, 0x10f), 0);
    assert_eq!(call(IS_LOADED, 0x10f), 0);
    assert_eq!(call(UNLOAD, 0x10f), 0);
}

/// An identity outside the table (0x0001, or a gap such as 0x0087) is refused by name.
#[test]
fn unknown_module_identities_are_refused_by_name() {
    let registry = fixture_registry();
    let memory = fixture_memory(0x10);
    for id in [0x0001, 0x0087] {
        let args = QueryArgs {
            integers: vec![id],
            memory: Arc::clone(&memory),
        };
        let error = registry
            .call(Call {
                backend: Backend::Lift,
                thread: 1,
                module: "libSceSysmodule",
                nid: LOAD,
                caller: 0x4000,
                args: &args,
            })
            .expect_err("refused");
        assert!(
            error.to_string().contains("not in the sourced table"),
            "{error}"
        );
    }
}
