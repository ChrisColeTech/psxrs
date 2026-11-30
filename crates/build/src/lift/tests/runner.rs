use super::*;

fn manifest(initializers: &[u64]) -> NativeManifest {
    let json = serde_json::json!({
        "schema": 1, "backend": "lift", "console": "PS4", "title": "t", "title_id": "TEST00003",
        "image_sha256": "", "modules": [], "exports": [], "imports": [], "patches": [],
        "fallbacks": [],
        "runtime": {
            "initializers": initializers, "finalizers": [], "tls_callbacks": [], "main": 0x40_0000,
            "thread_entry": null, "callback": null, "red_zone_leaf": null,
            "process_parameters": null, "main_stack_size": 0x10_0000, "boundary": null
        }
    });
    serde_json::from_value(json).expect("manifest")
}

/// Module initializers are called in manifest order with rdi, rsi and rdx cleared, as the native
/// backend calls them with zero arguments: libc's init routine tail-calls a non-zero rdx.
#[test]
fn initializers_run_in_order_with_zero_arguments() {
    let source = source(&manifest(&[0x1_4200_0000, 0x1_4170_0000]), 0x40_0000).expect("source");
    let table = source.find("inits[]={").expect("initializer table");
    let first = source[table..]
        .find("0x142000000ull")
        .expect("libc initializer");
    let second = source[table..]
        .find("0x141700000ull")
        .expect("second initializer");
    assert!(first < second);
    assert!(source.contains("{c.gpr[7]=0;c.gpr[6]=0;c.gpr[2]=0;run_at(&c,inits[i]);}"));
}
