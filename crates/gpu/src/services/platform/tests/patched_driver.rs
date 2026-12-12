use ash::vk;

use super::{chains, is_patched};

#[test]
fn the_encoders_are_chained_only_for_the_queue_s_family_with_render_on() {
    assert!(chains(0, Some("0"), Some("1")));
    assert!(chains(2, Some("2"), Some("1")));
    assert!(!chains(0, Some("1"), Some("1")), "another family's queue");
    assert!(
        !chains(0, Some("0"), Some("0")),
        "render encoders not chained: a run's choice"
    );
    assert!(!chains(0, Some("0"), None));
    assert!(!chains(0, None, Some("1")), "not the patched build");
}

#[test]
fn only_moltenvk_marked_as_psxrs_s_build_is_patched() {
    let moltenvk = vk::DriverId::MOLTENVK;
    assert!(is_patched(moltenvk, "1.4.2 psxrs"));
    assert!(!is_patched(moltenvk, "1.4.2"), "the SDK's MoltenVK");
    assert!(!is_patched(
        vk::DriverId::NVIDIA_PROPRIETARY,
        "591.44 psxrs"
    ));
    assert!(!is_patched(moltenvk, "psxrs 1.4.2"));
}
