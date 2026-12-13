//! Real Fence, Done, generation lock and assignment condition. Only device operations
//! are substituted. The pending notification and wait result share one ordered channel.

use super::*;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::SeqCst};
use std::sync::{TryLockError, mpsc};
use std::time::Duration;

#[path = "fence_controls.rs"]
mod controls;

pub(super) enum Owner {
    Device(Arc<Context>),
    Cpu(Cpu),
}

impl std::ops::Deref for Owner {
    type Target = Arc<Context>;
    fn deref(&self) -> &Self::Target {
        match self {
            Self::Device(context) => context,
            Self::Cpu(_) => panic!("CPU fence reached Vulkan"),
        }
    }
}

impl Owner {
    pub(super) fn observe(&self, proxy: &Proxy) {
        if let Self::Cpu(cpu) = self {
            cpu.resolutions.fetch_add(1, SeqCst);
            if matches!(proxy, Proxy::Pending) {
                let _ = cpu.events.send(Event::Pending);
            }
        }
    }
}

enum Event {
    Pending,
    Returned(Result<(), Error>),
}

pub(super) struct Cpu {
    events: mpsc::Sender<Event>,
    resolutions: AtomicUsize,
    polls: AtomicUsize,
    waits: AtomicUsize,
    signal: AtomicBool,
    reject: AtomicBool,
}

impl Cpu {
    pub(super) fn wait(&self) -> Result<(), Error> {
        self.waits.fetch_add(1, SeqCst);
        if self.reject.load(SeqCst) {
            return Err(Error::Driver("injected wait".into()));
        }
        Ok(())
    }

    pub(super) fn poll(&self) -> Outcome {
        self.polls.fetch_add(1, SeqCst);
        if self.signal.load(SeqCst) {
            Outcome::Signalled
        } else {
            Outcome::Pending
        }
    }
}

impl Fence {
    /// Whether the last generation is proved by another fence.
    pub fn by_other(&self) -> bool {
        self.proxy
            .lock()
            .is_ok_and(|proxy| matches!(*proxy, Proxy::Other(..)))
    }

    fn cpu(&self) -> &Cpu {
        let Owner::Cpu(cpu) = &self.context else {
            panic!("not a CPU fence")
        };
        cpu
    }

    fn counts(&self) -> (usize, usize, usize) {
        let cpu = self.cpu();
        (
            cpu.resolutions.load(SeqCst),
            cpu.waits.load(SeqCst),
            cpu.polls.load(SeqCst),
        )
    }
}

fn fixture() -> (Arc<Fence>, mpsc::Receiver<Event>) {
    let (events, rx) = mpsc::channel();
    let fence = Fence {
        context: Owner::Cpu(Cpu {
            events,
            resolutions: AtomicUsize::new(0),
            waits: AtomicUsize::new(0),
            polls: AtomicUsize::new(0),
            signal: AtomicBool::new(false),
            reject: AtomicBool::new(false),
        }),
        handle: vk::Fence::null(),
        state: Mutex::default(),
        proxy: Mutex::new(Proxy::Own),
        joined: Condvar::new(),
    };
    (Arc::new(fence), rx)
}

// Observe either return or actual proxy resolution. Rescue even the buggy wait before
// asserting. A current waiter must still exclude reset while waiting for assignment.
fn pending_wait(
    owner: &Arc<Fence>,
    rx: &mpsc::Receiver<Event>,
    ticket: Done,
    current: bool,
) -> Result<(), Error> {
    let tx = owner.cpu().events.clone();
    let waiter = std::thread::spawn(move || {
        let _ = tx.send(Event::Returned(ticket.wait()));
    });
    let receive = || rx.recv_timeout(Duration::from_secs(5));
    let first = receive();
    let pending = matches!(first, Ok(Event::Pending));
    let excluded = matches!(owner.state.try_lock(), Err(TryLockError::WouldBlock));
    let result = if pending || first.is_err() {
        owner.joined_to(None);
        receive()
    } else {
        first
    };
    let Event::Returned(result) = result.unwrap() else {
        panic!("duplicate resolution")
    };
    waiter.join().unwrap();
    assert_eq!(
        pending,
        current,
        "entered pending generation {}",
        owner.serial()
    );
    assert_eq!(excluded, current);
    result
}

#[test]
fn old_ticket_returns_before_assignment_but_current_excludes_reset() {
    let (owner, rx) = fixture();
    let old = owner.arm().unwrap().0;
    old.wait().unwrap();
    let current = owner.arm().unwrap().0;
    owner.joining();
    assert_eq!(owner.serial(), 2);
    assert!(old.is_done());
    assert!(!current.is_done());
    pending_wait(&owner, &rx, old, false).unwrap();
    assert_eq!(owner.counts(), (1, 1, 0));
    assert_eq!(owner.waited().unwrap(), Duration::ZERO);
    assert!(owner.arm().is_err());
    pending_wait(&owner, &rx, current, true).unwrap();
    assert_eq!(owner.counts(), (2, 2, 0));
    assert!(owner.arm().is_ok());
}

#[test]
fn joined_member_uses_old_owner_serial_after_rearm() {
    let (last, rx) = fixture();
    let (member, _) = fixture();
    let ticket = member.arm().unwrap().0;
    member.joining();
    last.arm().unwrap().0.wait().unwrap();
    member.joined_to(Some((last.clone(), last.serial())));
    let next = last.arm().unwrap().0;
    last.joining();
    pending_wait(&last, &rx, ticket, false).unwrap();
    assert_eq!(member.counts(), (1, 0, 0));
    assert_eq!(last.counts(), (1, 1, 0));
    assert!(!next.is_done());
    pending_wait(&last, &rx, next, true).unwrap();
}

#[test]
fn zero_future_and_failed_owner_do_not_resolve_pending() {
    let (owner, rx) = fixture();
    let first = owner.arm().unwrap().0;
    first.wait().unwrap();
    owner.arm().unwrap();
    owner.joining();
    for serial in [0, 3] {
        assert_eq!(owner.outcome(serial), Outcome::Failed);
        let ticket = Done::new(owner.clone(), serial);
        let result = pending_wait(&owner, &rx, ticket, false);
        if serial == 0 {
            result.unwrap();
        } else {
            assert!(matches!(result, Err(Error::Driver(s)) if s == words::SERIAL));
        }
    }
    owner.fail();
    assert_eq!(owner.outcome(1), Outcome::Failed);
    let result = pending_wait(&owner, &rx, first, false);
    assert!(matches!(result, Err(Error::Driver(s)) if s == words::FAILED));
    assert_eq!(owner.counts(), (1, 1, 0));
}

#[test]
fn joined_poll_retries_then_proves_both_without_wait() {
    let (last, _) = fixture();
    let (member, _) = fixture();
    let own = last.arm().unwrap().0;
    let ticket = member.arm().unwrap().0;
    member.joining();
    member.joined_to(Some((last.clone(), last.serial())));
    assert!(!ticket.is_done());
    last.cpu().signal.store(true, SeqCst);
    assert!(ticket.is_done() && own.is_done());
    ticket.wait().unwrap();
    assert_eq!(last.counts(), (0, 0, 2));
    assert_eq!(member.counts(), (0, 0, 0));
}

#[test]
fn joined_wait_propagates_first_error_and_refuses_retry() {
    let (last, _) = fixture();
    let (member, _) = fixture();
    let own = last.arm().unwrap().0;
    let ticket = member.arm().unwrap().0;
    member.joining();
    member.joined_to(Some((last.clone(), last.serial())));
    last.cpu().reject.store(true, SeqCst);
    assert!(matches!(ticket.wait(), Err(Error::Driver(s)) if s == "injected wait"));
    for done in [ticket, own] {
        assert!(done.is_done());
        assert!(matches!(done.wait(), Err(Error::Driver(s)) if s == words::FAILED));
    }
    assert!(member.arm().is_err() && last.arm().is_err());
    assert_eq!(last.counts(), (1, 1, 0));
    assert_eq!(member.counts(), (1, 0, 0));
}
