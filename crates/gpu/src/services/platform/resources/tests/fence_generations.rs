use super::{Error, Outcome, State};

#[test]
fn failed_proxy_poll_cannot_make_a_joined_wait_succeed() {
    let (mut member, mut last) = (State::default(), State::default());
    let a = member.arm(|| Ok(())).unwrap();
    let b = last.arm(|| Ok(())).unwrap();
    let failed = || Err(Error::Driver("failed group fence".into()));
    assert!(last.wait(b, failed).is_err());
    let status = member.poll(a, || last.poll(b, || panic!("failed generation queried")));
    assert_eq!(status, Outcome::Failed);
    assert!(member.wait(a, || last.wait(b, failed)).is_err());
    assert!(!member.idle());
}

#[test]
fn successful_group_signal_proves_both_generations() {
    let (mut member, mut last) = (State::default(), State::default());
    let a = member.arm(|| Ok(())).unwrap();
    let b = last.arm(|| Ok(())).unwrap();
    member.poll(a, || last.poll(b, || Outcome::Signalled));
    member.wait(a, || panic!("already proved")).unwrap();
    assert!(member.idle() && last.idle());
}

#[test]
fn earlier_signal_and_later_failure_are_distinct() {
    let mut state = State::default();
    let old = state.arm(|| Ok(())).unwrap();
    let history = state.track(8, true).unwrap();
    state.wait(old, || Ok(())).unwrap();
    let new = state.arm(|| Ok(())).unwrap();
    let current = state.track(8, true).unwrap();
    assert!(
        state
            .wait(new, || Err(Error::Driver("lost".into())))
            .is_err()
    );
    assert_eq!(history.result(), "wait succeeded");
    assert_eq!(current.result(), "wait failed");
    // A fresh proxy query must not bypass the owner's sticky wait error.
    assert_eq!(state.poll(old, || panic!("reused")), Outcome::Failed);
    assert!(state.wait(old, || panic!("reused")).is_err());
    assert_eq!(state.poll(new, || panic!("failed")), Outcome::Failed);
    assert_eq!(state.poll(new + 1, || panic!("future")), Outcome::Failed);
    assert!(!state.idle());
}

#[test]
fn tracing_keeps_old_proof_and_preserves_the_original_failure() {
    for enabled in [false, true] {
        let mut state = State::default();
        let first = state.arm(|| Ok(())).unwrap();
        let first_proof = state.track(7, enabled);
        assert_eq!(state.proof().is_some(), enabled);
        state.wait(first, || Ok(())).unwrap();
        let second = state.arm(|| Ok(())).unwrap();
        let second_proof = state.track(7, enabled);
        assert_eq!(second_proof.is_some(), enabled);
        assert_eq!(
            state.poll(first, || panic!("wrong generation")),
            Outcome::Signalled
        );
        assert_eq!(state.poll(second, || Outcome::Pending), Outcome::Pending);
        if let Some(ticket) = &second_proof {
            assert_eq!(ticket.result(), "unobserved");
        }
        let error = state.wait(second, || Err(Error::Driver("injected fault".into())));
        assert!(matches!(error, Err(Error::Driver(reason)) if reason == "injected fault"));
        assert!(state.wait(second, || panic!("retry")).is_err());
        assert!(state.arm(|| panic!("reset")).is_err());
        if enabled {
            assert_eq!(first_proof.unwrap().result(), "wait succeeded");
            assert_eq!(second_proof.unwrap().result(), "wait failed");
        }
    }
}

#[test]
fn proof_is_passive_and_a_rejected_submission_cannot_be_rearmed() {
    let mut state = State::default();
    let serial = state.arm(|| Ok(())).unwrap();
    let proof = state.track(5, true).unwrap();
    state.fail();
    assert_eq!(proof.result(), "submission failed");
    assert_eq!(state.poll(serial, || panic!("queried")), Outcome::Failed);
    assert!(state.wait(serial, || panic!("waited")).is_err());
    assert!(!state.idle());
}
