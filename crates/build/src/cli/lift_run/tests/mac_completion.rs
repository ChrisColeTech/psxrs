use super::completion;

#[test]
fn only_the_runners_explicit_host_end_with_a_live_stop_is_clean() {
    assert_eq!(completion(0, false, None), Ok(()));
    assert_eq!(completion(-1, true, None), Ok(()));
    assert_eq!(
        completion(-1, false, None).unwrap_err(),
        "lift guest halted (exit -1)"
    );
    for stopping in [false, true] {
        assert_eq!(
            completion(1, stopping, None).unwrap_err(),
            "lift guest halted (exit 1)"
        );
        assert_eq!(
            completion(4, stopping, None).unwrap_err(),
            "lift guest halted (exit 4)"
        );
    }
}

#[test]
fn a_prior_fault_wins_even_if_main_was_released_by_shutdown() {
    for exit in [-1, 0, 1] {
        let result = completion(exit, true, Some("unavailable import".into()));
        assert_eq!(
            result.unwrap_err(),
            "lift guest stopped at unavailable import"
        );
    }
}
