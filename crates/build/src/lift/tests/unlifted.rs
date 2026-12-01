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
fn an_end_is_counted_unless_it_stops_and_apart_after_a_call() {
    let counted = |code: &[u8]| {
        let counts = count(&[function(0x1000, code)], &BTreeSet::new());
        (counts.sites, counts.call_sites)
    };
    // inc eax
    assert_eq!(counted(&[0xff, 0xc0]), (1, 0));
    // call rax, and call rax; nop
    assert_eq!(counted(&[0xff, 0xd0]), (0, 1));
    assert_eq!(counted(&[0xff, 0xd0, 0x90]), (0, 1));
    // je to the nop; call rax; nop: the nop runs without the call
    assert_eq!(counted(&[0x74, 2, 0xff, 0xd0, 0x90]), (1, 0));
    // call rax; inc eax
    assert_eq!(counted(&[0xff, 0xd0, 0xff, 0xc0]), (1, 0));
    // call rax; ud2
    assert_eq!(counted(&[0xff, 0xd0, 0x0f, 0x0b]), (0, 0));
    let call = [function(0x1000, &[0xff, 0xd0]), function(0x1002, &[0xc3])];
    assert_eq!(count(&call, &BTreeSet::new()), UnliftedJumps::default());
    let data = count(&call[..1], &BTreeSet::from([0x1000]));
    assert_eq!((data.data_sites, data.call_sites), (1, 0));
}

#[test]
fn jumps_of_decoded_data_are_counted_apart() {
    let counts = count(&[function(0x1000, &LEAVES)], &BTreeSet::from([0x1000]));
    assert_eq!((counts.sites, counts.targets), (0, 0));
    assert_eq!((counts.data_sites, counts.data_targets), (1, 1));
}
