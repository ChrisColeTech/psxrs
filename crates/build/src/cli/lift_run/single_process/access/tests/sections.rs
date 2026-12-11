//! The device's sections are the committed runs cut to the GPU's mappings.

use super::within;

#[test]
fn only_the_parts_of_committed_runs_the_gpu_mapped_are_sections() {
    let runs = [(0x4000, 0x10000), (0x20000, 0x4000), (0x40000, 0x8000)];
    let gpu = [(0x0, 0x8000), (0xc000, 0x18000), (0x44000, 0x1000)];
    let parts = within(&runs, &gpu);
    let expected = vec![
        (0x4000, 0x4000),
        (0xc000, 0x8000),
        (0x20000, 0x4000),
        (0x44000, 0x1000),
    ];
    assert_eq!(parts, expected);
    assert!(within(&runs, &[]).is_empty(), "no GPU mapping, no section");
    assert!(
        within(&[], &gpu).is_empty(),
        "nothing committed, no section"
    );
}
