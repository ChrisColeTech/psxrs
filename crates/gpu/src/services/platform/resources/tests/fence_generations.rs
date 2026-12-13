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
    state.wait(old, || Ok(())).unwrap();
    let new = state.arm(|| Ok(())).unwrap();
    assert!(state.wait(new, || Err(Error::Driver("lost".into()))).is_err());
    assert_eq!(state.poll(old, || panic!("reused")), Outcome::Signalled);
    assert_eq!(state.poll(new, || panic!("failed")), Outcome::Failed);
    assert_eq!(state.poll(new + 1, || panic!("future")), Outcome::Failed);
    assert!(!state.idle());
}
