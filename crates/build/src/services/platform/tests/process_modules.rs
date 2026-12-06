#![allow(clippy::expect_used)]

//! The modules of this test process: its own executable and ntdll are listed, each holding an
//! address of its own.

use super::modules_of;

#[test]
fn this_process_lists_its_executable_and_ntdll() {
    let modules = modules_of(std::process::id()).expect("modules");
    let inside = |address: u64| {
        let found = modules
            .iter()
            .find(|it| (it.base..it.base + it.bytes).contains(&address));
        found.map(|it| it.name.to_ascii_lowercase())
    };
    let own = (this_process_lists_its_executable_and_ntdll as fn()) as usize as u64;
    let name = inside(own).expect("this function is in a module");
    assert!(name.ends_with(".exe"), "{name}");
    assert!(
        modules
            .iter()
            .any(|it| it.name.eq_ignore_ascii_case("ntdll.dll")),
        "ntdll is loaded"
    );
}
