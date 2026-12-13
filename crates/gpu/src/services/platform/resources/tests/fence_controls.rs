//! Controls that must pass with either proxy resolution order.

use super::*;

#[test]
fn current_member_waits_for_last_fence_assignment() {
    let (last, rx) = fixture();
    let (member, _) = fixture();
    let own = last.arm().unwrap().0;
    last.joining();
    let ticket = member.arm().unwrap().0;
    member.joining();
    member.joined_to(Some((last.clone(), last.serial())));
    assert!(!ticket.is_done() && !own.is_done());
    assert_eq!(last.counts(), (0, 0, 0));
    pending_wait(&last, &rx, ticket, true).unwrap();
    assert!(own.is_done());
    assert_eq!(last.counts(), (1, 1, 0));
    assert_eq!(member.counts(), (1, 0, 0));
}

#[test]
fn apart_poll_pending_then_wait_owns_the_device_query() {
    let (owner, _) = fixture();
    let ticket = owner.arm().unwrap().0;
    assert!(!ticket.is_done());
    ticket.wait().unwrap();
    assert!(ticket.is_done());
    assert_eq!(owner.counts(), (1, 1, 1));
}

#[test]
fn old_member_poll_cannot_upgrade_a_failed_owner_to_success() {
    let (last, _) = fixture();
    let (member, _) = fixture();
    let ticket = member.arm().unwrap().0;
    member.joining();
    let old = last.arm().unwrap().0;
    member.joined_to(Some((last.clone(), last.serial())));
    old.wait().unwrap();
    last.arm().unwrap();
    last.fail();
    assert_eq!(member.outcome(1), Outcome::Failed);
    assert!(ticket.is_done(), "failure is ready, not signalled");
    assert!(matches!(ticket.wait(), Err(Error::Driver(s)) if s == words::FAILED));
    assert!(member.arm().is_err());
    assert_eq!(last.cpu().waits.load(SeqCst), 1);
    assert_eq!(last.cpu().polls.load(SeqCst), 0);
}
