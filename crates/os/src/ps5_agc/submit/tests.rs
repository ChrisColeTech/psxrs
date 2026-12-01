use super::{DUMP_FROM, is_saved};

#[test]
fn eight_buffers_are_saved_from_the_one_named() {
    let saved = |wanted: &str| -> Vec<u32> {
        (0..60)
            .filter(|submit| is_saved(*submit, wanted) == Ok(true))
            .collect()
    };
    assert_eq!(saved("0"), (0..8).collect::<Vec<_>>());
    assert_eq!(saved("41"), (41..49).collect::<Vec<_>>());
    let error = is_saved(0, "first").expect_err("not a number");
    assert_eq!(error.import, DUMP_FROM);
    assert!(error.detail.contains("first"), "{error}");
}
