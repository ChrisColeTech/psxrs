use super::*;

#[test]
fn overlap_old_proof_never_waits_for_reused_fence_generation() {
    let mut state = State::default();
    let first = state.arm(|| Ok(())).unwrap();
    assert!(state.arm(|| panic!("reset pending fence")).is_err());
    state.wait(first, || Ok(())).unwrap();
    let first_wait = state.waited;
    state.wait(first, || panic!("duplicate wait")).unwrap();
    assert_eq!(
        state.waited, first_wait,
        "dependency wait is retained until slot reuse"
    );
    let second = state.arm(|| Ok(())).unwrap();
    assert_eq!(state.waited, Duration::ZERO);
    assert!(second > first);
    state
        .wait(first, || panic!("waited for unrelated later work"))
        .unwrap();
    assert!(!state.idle());
    state.wait(second, || Ok(())).unwrap();
    assert!(state.idle());
}

#[test]
fn overlap_failed_fence_wait_permanently_refuses_wait_reset_and_success() {
    let mut state = State::default();
    let serial = state.arm(|| Ok(())).unwrap();
    assert!(
        state
            .wait(serial, || Err(Error::Driver("device lost".into())))
            .is_err()
    );
    assert!(!state.idle());
    assert!(
        state
            .wait(serial, || panic!("retried failed wait"))
            .is_err()
    );
    assert!(state.arm(|| panic!("reset uncertain fence")).is_err());
}

#[test]
fn overlap_reset_failure_never_arms_a_new_submission() {
    let mut state = State::default();
    assert!(state.arm(|| Err(Error::Driver("reset".into()))).is_err());
    assert_eq!(state.sent, 0);
    assert!(!state.idle());
    assert!(state.arm(|| panic!("retried reset")).is_err());
}
