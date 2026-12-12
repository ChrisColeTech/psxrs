use ash::vk;

use super::is_patched;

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
