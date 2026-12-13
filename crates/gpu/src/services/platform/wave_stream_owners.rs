//! Recording and retirement boundaries for displaced imports and deferred image owners.
use super::{Error, Observe};

/// A begun command can contain transfers even with zero dispatches.
pub(in crate::services::platform::wave_stream) fn busy(sent: usize, begun: Option<bool>) -> bool {
    sent != 0 || begun == Some(true)
}

/// A failed wait leaves that run and its successors sent and all owners held.
pub(super) fn drain<T, S: Observe>(
    sent: &mut Vec<T>,
    spare: &mut Vec<T>,
    pending: &mut Vec<Box<dyn Send>>,
    sample: &mut S,
    mut wait: impl FnMut(&mut T, &mut S) -> Result<(), Error>,
) -> Result<(), Error> {
    while let Some(run) = sent.first_mut() {
        wait(run, sample)?;
        spare.push(sent.remove(0));
    }
    sample.cleanup();
    pending.clear();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{Error, busy, drain};
    use std::sync::Arc;

    #[test]
    fn recorded_transfer_without_dispatch_and_sent_without_open_both_hold_owners() {
        assert!(busy(0, Some(true)));
        assert!(busy(1, None));
        assert!(busy(1, Some(false)));
        assert!(!busy(0, Some(false)));
        assert!(!busy(0, None));
    }

    #[test]
    fn partial_success_then_failed_wait_does_not_release_a_displaced_map() {
        let owner = Arc::new(());
        let witness = Arc::downgrade(&owner);
        let mut pending: Vec<Box<dyn Send>> = vec![Box::new(owner)];
        let mut sent = vec![1, 2, 3];
        let mut spare = Vec::new();
        let result = drain(&mut sent, &mut spare, &mut pending, &mut (), |id, _| {
            assert!(witness.upgrade().is_some());
            if *id == 2 {
                Err(Error::Driver("wait".into()))
            } else {
                Ok(())
            }
        });
        assert!(result.is_err());
        assert_eq!(spare, [1]);
        assert_eq!(sent, [2, 3]);
        assert!(busy(sent.len(), None));
        assert!(witness.upgrade().is_some());
    }

    #[test]
    fn owners_live_through_the_last_wait_and_drop_after_success() {
        let owner = Arc::new(());
        let witness = Arc::downgrade(&owner);
        let mut pending: Vec<Box<dyn Send>> = vec![Box::new(owner)];
        let mut sent = vec![1, 2];
        let mut spare = Vec::new();
        drain(&mut sent, &mut spare, &mut pending, &mut (), |_, _| {
            assert!(witness.upgrade().is_some());
            Ok(())
        })
        .unwrap();
        assert_eq!(spare, [1, 2]);
        assert!(!busy(sent.len(), None));
        assert!(witness.upgrade().is_none());
    }
}
