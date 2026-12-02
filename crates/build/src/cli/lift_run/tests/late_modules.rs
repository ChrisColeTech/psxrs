use os::late_modules::LoadGate;
use relinker::constants::LATE_UNBOUND;

use super::*;

/// A build of a main program and a late module that exports a function and an object, and what
/// the main program imports: them (`late`), or nothing from it.
fn manifest(late: bool) -> Manifest {
    let module = |path: &str, main: bool, start: Option<u64>| {
        serde_json::json!({
            "path": path, "main": main, "original_base": 0, "selected_base": 0, "entry": 0,
            "tls_slot": null, "tls": null, "initializer": start, "finalizer": start,
            "output": "", "sha256": "", "segments": []
        })
    };
    let export = |library: &str, nid: &str, address: u64| {
        serde_json::json!({
            "module": "Media/late.prx", "library": library, "nid": nid, "address": address
        })
    };
    let import = |slot: u64, nid: &str, kind: u8| {
        serde_json::json!({
            "requester": "eboot.bin", "slot": slot, "nid": nid, "library": "libLate",
            "module": "", "resolution": "deferred", "provider": "Media/late.prx",
            "symbol_kind": kind
        })
    };
    let mut modules = vec![module("eboot.bin", true, None)];
    let (mut imports, mut addends) = (Vec::new(), Vec::new());
    if late {
        let mut one = module("Media/late.prx", false, Some(0x2000));
        one["late"] = serde_json::json!({ "refused": null });
        modules.push(one);
        imports = vec![
            import(0x1000, "FUNCTION001", 2),
            import(0x1008, "OBJECT00001", 1),
        ];
        addends = vec![0, 16];
    }
    let json = serde_json::json!({
        "schema": 2, "backend": "lift", "title_id": "", "functions": 0, "instructions": 0,
        "conservative_functions": 0, "conservative_instructions": 0,
        "excluded_weak_functions": 0, "excluded_weak_instructions": 0, "demand_functions": 0,
        "demand_instructions": 0, "exclusions": [], "proven_jump_table_targets": 0,
        "proven_only_functions": 0, "proven_only_instructions": 0, "chunks": 0, "objects": 0,
        "modules": [], "imports": imports, "runtime_modules": modules,
        "exports": [
            export("libLate", "FUNCTION001", 0x2100), export("libLate", "OBJECT00001", 0x3000),
        ],
        "runtime": {
            "initializers": [], "finalizers": [], "tls_callbacks": [], "main": 0,
            "thread_entry": null, "callback": null, "red_zone_leaf": null,
            "process_parameters": null, "main_stack_size": 0, "boundary": null
        },
        "unsupported": [], "cache_hits": 0, "cache_misses": 0, "output_sha256": "",
        "output_bytes": 0, "hashes": {}, "elapsed_ms": {},
        "link": { "protocol": 1, "code": 2, "entry": 0, "addends": addends, "image": "" }
    });
    serde_json::from_value(json).expect("manifest")
}

#[test]
fn a_late_module_has_its_slots_and_shares_its_gate_with_the_queries() {
    let manifest = manifest(true);
    let records = super::super::modules::records(&manifest);
    let list = loadable(&manifest, &records).expect("list");
    assert_eq!(list.len(), 2, "{list:?}");
    let (main, late) = (&list[0], &list[1]);
    assert!(main.main && !main.late && main.slots.is_empty());
    assert_eq!(main.gate, LoadGate::default());
    assert_eq!((late.path.as_str(), late.late), ("Media/late.prx", true));
    assert_eq!((late.start, late.stop), (Some(0x2000), Some(0x2000)));
    // the addend is added once more, when it is loaded
    assert_eq!(late.slots, [(0x1000, 0x2100), (0x1008, 0x3010)]);
    assert_eq!(late.exports.len(), 2);
    assert_eq!(late.gate, records[1].gate);
    assert_ne!(late.gate, LoadGate::default());
    assert_ne!(late.gate, LoadGate::closed(), "each has its own");

    let mut unrecorded = manifest;
    unrecorded.link = None;
    let error = loadable(&unrecorded, &records).expect_err("no addends");
    assert!(error.to_string().contains("addends"), "{error}");
}

#[test]
fn a_call_into_a_module_that_is_not_loaded_names_it_unless_the_hle_has_the_function() {
    let manifest = manifest(true);
    let mut registry = Registry::default();
    register_unloaded(&mut registry, &manifest).expect("registers");
    assert!(registry.contains("libLate", "FUNCTION001"));
    assert!(!registry.contains("libLate", "OBJECT00001"), "no function");
    let mut registry = Registry::default();
    let function: os::HostFunction = Arc::new(|_| Ok(os::Value::Integer(0)));
    let added = registry.register("libLate", "FUNCTION001", "name", function);
    added.expect("the HLE's own");
    let error = register_unloaded(&mut registry, &manifest).expect_err("both");
    let error = error.to_string();
    assert!(
        error.contains("Media/late.prx") && error.contains("FUNCTION001"),
        "{error}"
    );
}

#[test]
fn only_a_title_with_late_data_keeps_a_range_unmapped() {
    assert_eq!(closed(&manifest(true)), LATE_UNBOUND);
    assert_eq!(closed(&manifest(false)), 0..0);
    let mut functions = manifest(true);
    functions.imports.retain(|import| import.symbol_kind == 2);
    assert_eq!(closed(&functions), 0..0);
}

/// The range is in the gap between the runner's thread stacks and its map area.
#[test]
fn the_runner_maps_nothing_in_the_unmapped_range() {
    let header = crate::lift::runner_header();
    let value = |name: &str| {
        let line = header.lines().find(|line| line.contains(name));
        let text = line.expect(name).rsplit(' ').next().expect("value");
        let text = text.trim_end_matches("ull");
        match text.strip_prefix("0x") {
            Some(digits) => u64::from_str_radix(digits, 16).expect(name),
            None => text.parse().expect(name),
        }
    };
    let (threads, stride) = (
        value("#define LX_THREADS "),
        value("#define LX_STACK_STRIDE "),
    );
    // a thread id is below LX_THREADS, and its stack's place is its id less one
    let last = value("#define LX_STACK ") + (threads - 2) * stride;
    assert_eq!(last, crate::constants::guest::LAST_STACK);
    assert!(last + stride <= LATE_UNBOUND.start);
    let tls = value("#define LX_THREADS ") * value("#define LX_TLS_STRIDE ");
    assert!(value("#define LX_TLS ") + tls <= LATE_UNBOUND.start);
    assert!(value("#define LX_DATA ") < LATE_UNBOUND.start);
    assert!(LATE_UNBOUND.end <= value("#define LX_MAP "));
}
