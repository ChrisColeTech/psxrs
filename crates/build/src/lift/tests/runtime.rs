use relinker::NativeManifest;

use crate::lift::runner;

fn manifest(guest: Option<relinker::GuestSpace>) -> NativeManifest {
    let mut json = serde_json::json!({
        "schema": 1, "backend": "lift", "console": "PS5", "title": "t", "title_id": "TEST00004",
        "image_sha256": "", "modules": [], "exports": [], "imports": [], "patches": [],
        "fallbacks": [],
        "runtime": {
            "initializers": [], "finalizers": [], "tls_callbacks": [], "main": 0x40_0000,
            "thread_entry": null, "callback": null, "red_zone_leaf": null,
            "process_parameters": null, "main_stack_size": 0x10_0000, "boundary": null
        }
    });
    if let Some(guest) = guest {
        json["runtime"]["guest"] = serde_json::to_value(guest).unwrap();
    }
    serde_json::from_value(json).unwrap()
}

/// The window, the span and the link-time values are the manifest's (W-ABI), per package; a
/// manifest from before them is PS4's.
#[test]
fn the_guest_space_is_the_manifests() {
    let ps5 = runner::source(&manifest(Some(relinker::constants::GUEST_PS5)), 0x40_0000).unwrap();
    assert!(
        ps5.contains("#define LX_GUEST_SIZE 0x10000000000ull\n"),
        "the 1 TiB window"
    );
    assert!(
        ps5.contains("#define LX_GUEST_SPAN 0x88000000000ull\n"),
        "the 8.5 TiB span"
    );
    let values = "const uint64_t lx_guest_base=0x10000000000ull,lx_guest_bound=0x88000000000ull;";
    assert!(ps5.contains(values));
    // Windows reserves the span past the window apart; macOS reserves window and span in one.
    #[cfg(windows)]
    let reserved = "LX_GUEST_BOUND>LX_GUEST_SIZE&&!VirtualAlloc(guest_base+LX_GUEST_SIZE";
    #[cfg(not(windows))]
    let reserved = "guest_base=vm_reserve((uint64_t)(uintptr_t)LX_GUEST_AT,LX_GUEST_BOUND);";
    assert!(
        ps5.contains(reserved),
        "the rest of the span is held reserved"
    );
    let ps4 = runner::source(&manifest(None), 0x40_0000).unwrap();
    let window = "#define LX_GUEST_SIZE 0x4000000000ull\n#define LX_GUEST_SPAN 0x4000000000ull\n";
    assert!(ps4.contains(window));
}

/// The parts get the values from the runtime (`LX_PART`); the image from its runner.
#[test]
fn the_runtime_holds_the_out_of_line_helpers_and_the_parts_values() {
    let text = super::source(relinker::constants::GUEST_PS5).unwrap();
    assert!(text.starts_with("#include \"psxrs_cpu.h\"\n"));
    assert!(text.contains("lx_vec_aes ( Cpu * c ,"));
    let values = "#if defined(LX_PART)\nconst uint64_t lx_guest_base=0x10000000000ull,\
                  lx_guest_bound=0x88000000000ull;\n#endif\n";
    assert!(text.ends_with(values), "{}", &text[text.len() - 200..]);
}
