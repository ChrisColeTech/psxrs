use super::{MutexObject, RELOCKS_KEPT};

/// Each relock answered EDEADLK leaves its thread one unlock over, and no other thread any.
#[test]
fn a_relock_leaves_its_own_thread_one_unlock_over() {
    let mut mutex = MutexObject::default();
    assert!(!mutex.left_over(18), "no relock yet");
    mutex.relocked(18);
    assert!(!mutex.left_over(7), "another thread's unlock");
    assert!(mutex.left_over(18));
    assert!(!mutex.left_over(18), "one relock, one unlock");
    mutex.relocked(18);
    mutex.relocked(7);
    mutex.relocked(18);
    assert!(mutex.left_over(18) && mutex.left_over(7) && mutex.left_over(18));
    assert!(!mutex.left_over(18) && !mutex.left_over(7));
}

/// A title that reads EDEADLK and unlocks once leaves its relocks here: only the newest
/// `RELOCKS_KEPT` are kept.
#[test]
fn the_oldest_relocks_are_forgotten() {
    let mut mutex = MutexObject::default();
    mutex.relocked(3);
    for _ in 0..RELOCKS_KEPT {
        mutex.relocked(18);
    }
    assert!(!mutex.left_over(3), "pushed out");
    let kept = (0..=RELOCKS_KEPT).filter(|_| mutex.left_over(18)).count();
    assert_eq!(kept, RELOCKS_KEPT);
}
