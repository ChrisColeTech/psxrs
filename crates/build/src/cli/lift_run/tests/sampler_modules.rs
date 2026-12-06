//! A RIP outside the image is named by its module and the export at or below it; a module
//! keeps its index when the list is read again, and a new one gets the next.

use super::super::exports::Exports;
use super::{Loaded, Modules, NO_EXPORT, NO_MODULE};

fn loaded(list: &[(u64, u64, &str)]) -> Vec<Loaded> {
    list.iter()
        .map(|&(base, bytes, name)| Loaded {
            base,
            bytes,
            name: name.to_owned(),
            path: format!(r"C:\x\{name}"),
        })
        .collect()
}

/// ntdll has two exports; every other module none.
fn exports(path: &str) -> Exports {
    match path.ends_with("ntdll.dll") {
        true => Exports::of(vec![
            (0x200, "NtWaitForSingleObject".to_owned()),
            (0x100, "NtDelayExecution".to_owned()),
        ]),
        false => Exports::default(),
    }
}

#[test]
fn a_rip_is_named_by_its_module_and_export() {
    let mut modules = Modules::default();
    modules.update(
        loaded(&[
            (0x7ff0_0000, 0x1000, "ntdll.dll"),
            (0x7fe0_0000, 0x2000, "ucrtbase.dll"),
        ]),
        exports,
    );
    let name = |rip| modules.name(modules.place(rip));
    assert_eq!(name(0x7ff0_0214), "ntdll.dll!NtWaitForSingleObject");
    assert_eq!(name(0x7ff0_01ff), "ntdll.dll!NtDelayExecution");
    assert_eq!(name(0x7ff0_0010), "ntdll.dll", "before every export");
    assert_eq!(name(0x7fe0_1fff), "ucrtbase.dll");
    assert_eq!(
        modules.place(0x7fe0_2000),
        (NO_MODULE, NO_EXPORT),
        "past its end"
    );
    assert_eq!(name(0x1000), "?", "before every module");
    let (ntdll, _) = modules.place(0x7ff0_0010);
    modules.update(
        loaded(&[
            (0x7fd0_0000, 0x1000, "nvoglv64.dll"),
            (0x7ff0_0000, 0x1000, "ntdll.dll"),
        ]),
        exports,
    );
    assert_eq!(modules.place(0x7ff0_0010).0, ntdll, "the same index");
    assert_eq!(modules.place(0x7fd0_0000).0, 2, "the next index");
    assert_eq!(modules.place(0x7fe0_0000).0, NO_MODULE, "unloaded");
}
