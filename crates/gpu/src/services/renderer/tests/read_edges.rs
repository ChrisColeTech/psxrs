use super::{Memory, Plan, Scratch, WordPath, original, values};
use crate::constants::DESCRIPTOR_SPAN_BYTES;

#[test]
fn prepare_overlaps_are_one_exact_union_and_long_adjacent_runs_split_at_cap() {
    let memory = Memory::new();
    let mut scratch = Scratch::default();
    let fields = vec![
        (WordPath::user_data(0).behind(0), 8),
        (WordPath::user_data(0).behind(4), 8),
        (WordPath::user_data(0).behind(3), 1),
    ];
    let expected: Vec<_> = fields
        .iter()
        .map(|(p, n)| original(p, &[0x1000, 0], &memory, *n))
        .collect();
    memory.reads.lock().expect("reads").clear();
    assert_eq!(
        values(&Plan::new(fields), &mut scratch, &[0x1000, 0], &memory).expect("overlap"),
        expected
    );
    assert_eq!(*memory.reads.lock().expect("reads"), [(0x1000, 48)]);
    memory.bytes.lock().expect("bytes").resize(0x20000, 0);
    memory.reads.lock().expect("reads").clear();
    let count = DESCRIPTOR_SPAN_BYTES / 16 + 1;
    values(
        &Plan::new(super::fields(count)),
        &mut scratch,
        &[0x1000, 0],
        &memory,
    )
    .expect("bounded spans");
    assert_eq!(
        *memory.reads.lock().expect("reads"),
        [
            (0x1000, DESCRIPTOR_SPAN_BYTES),
            (0x1000 + DESCRIPTOR_SPAN_BYTES as u64, 16)
        ]
    );
}
