use super::*;

fn function(start: u64, code: &[u8]) -> DecodedFunction {
    translator::decode_function("f", code, start, start + code.len() as u64)
        .unwrap()
        .with_tables(Vec::new())
}

/// `jmp +0x10` (leaves the function) and `je` to the `ret` inside it.
const LEAVES: [u8; 5] = [0x74, 0x02, 0xeb, 0x10, 0xc3];

#[test]
fn a_jump_to_no_function_is_counted_and_one_to_a_start_is_not() {
    let lost = [function(0x1000, &LEAVES), function(0x2000, &[0xc3])];
    let counts = count(&lost, &BTreeSet::new());
    assert_eq!((counts.sites, counts.targets), (1, 1));
    let lifted = [function(0x1000, &LEAVES), function(0x1014, &[0xc3])];
    assert_eq!(count(&lifted, &BTreeSet::new()), UnliftedJumps::default());
}

#[test]
fn a_switch_case_without_code_is_counted_once_per_distinct_target() {
    let switch = function(0x1000, &[0xff, 0xe0]).with_tables(vec![translator::JumpTable {
        branch: 0x1000,
        table: 0x3000,
        targets: vec![0x5000, 0x5000, 0x1000],
    }]);
    let counts = count(&[switch], &BTreeSet::new());
    assert_eq!((counts.sites, counts.targets), (1, 1));
}

#[test]
fn jumps_of_decoded_data_are_counted_apart() {
    let counts = count(&[function(0x1000, &LEAVES)], &BTreeSet::from([0x1000]));
    assert_eq!((counts.sites, counts.targets), (0, 0));
    assert_eq!((counts.data_sites, counts.data_targets), (1, 1));
}
