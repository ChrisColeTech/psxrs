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

/// A generation whose work has ended (the timeline) proves its results, never its reuse: the
/// fence is armed again only once it is waited for too.
#[test]
fn an_ended_generation_proves_results_but_is_not_reusable_until_its_fence() {
    let mut state = State::default();
    let first = state.arm(|| Ok(())).unwrap();
    assert!(!state.poll_reached(first, || false));
    state.reach(first, || Ok(())).unwrap();
    state.reach(first, || panic!("waited twice")).unwrap();
    assert!(state.poll_reached(first, || panic!("asked the timeline again")));
    assert!(!state.idle(), "ended is not settled");
    assert!(state.arm(|| panic!("reset before its fence")).is_err());
    assert!(!state.poll(first, || false), "the fence is still asked");
    state.wait(first, || Ok(())).unwrap();
    assert!(state.idle());
    let second = state.arm(|| Ok(())).unwrap();
    state
        .reach(first, || panic!("waited for a later generation"))
        .unwrap();
    assert!(!state.poll_reached(second, || false));
}

/// A failed wait for the work's end refuses every later wait and the fence's reset.
#[test]
fn a_failed_wait_for_the_end_refuses_reuse() {
    let mut state = State::default();
    let serial = state.arm(|| Ok(())).unwrap();
    let lost = state.reach(serial, || Err(Error::Driver("device lost".into())));
    assert!(lost.is_err());
    assert!(
        state
            .wait(serial, || panic!("waited after a failure"))
            .is_err()
    );
    assert!(state.arm(|| panic!("reset after a failure")).is_err());
}
