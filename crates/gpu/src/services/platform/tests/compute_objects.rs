//! Which modules need subgroups of 32 (`reads_other_lanes`), from their words alone.

use super::{CAPABILITY_WORD, GROUP_NON_UNIFORM, reads_other_lanes, reconverges};

/// SPIR-V's magic, version, generator, bound and schema.
const HEADER: [u32; 5] = [0x0723_0203, 0x0001_0600, 0, 64, 0];
/// `OpCapability Shader`.
const SHADER: [u32; 2] = [CAPABILITY_WORD, 1];

#[test]
fn only_a_module_that_declares_group_operations_reads_other_lanes() {
    let plain = [&HEADER[..], &SHADER].concat();
    assert!(!reads_other_lanes(&plain));
    let lanes = [&HEADER[..], &SHADER, &[CAPABILITY_WORD, GROUP_NON_UNIFORM]].concat();
    assert!(reads_other_lanes(&lanes));
    // The value 61 elsewhere, as an operand of another instruction, doesn't count.
    let operand = [
        &HEADER[..],
        &SHADER,
        &[0x0004_002b, 1, 2, GROUP_NON_UNIFORM],
    ]
    .concat();
    assert!(!reads_other_lanes(&operand));
}

/// `OpExecutionMode %main MaximallyReconvergesKHR`, and another mode.
#[test]
fn only_a_module_that_declares_maximal_reconvergence_needs_it() {
    let plain = [&HEADER[..], &SHADER, &[0x0003_0010, 4, 7]].concat();
    assert!(!reconverges(&plain));
    let declared = [
        &HEADER[..],
        &SHADER,
        &[0x0003_0010, 4, 7, 0x0003_0010, 4, 6023],
    ]
    .concat();
    assert!(reconverges(&declared));
    // The value elsewhere, as an operand of another instruction, doesn't count.
    let operand = [&HEADER[..], &SHADER, &[0x0004_002b, 1, 2, 6023]].concat();
    assert!(!reconverges(&operand));
}
