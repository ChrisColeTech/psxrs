//! Completion-visible labels must also preserve the rectangle validator's refusal semantics.
use super::{DrawObjects, rectangles::Count, retirement::Retention};
use crate::model::Error;
use crate::services::completion::{Completion, Done};
use std::sync::Arc;

struct Checked {
    done: Done,
    counts: Vec<Arc<Count>>,
    retention: Retention,
}

impl Completion for Checked {
    fn wait(&self, _: u64) -> Result<(), Error> {
        self.retention.check()?;
        let result = self
            .done
            .wait()
            .and_then(|()| self.counts.iter().try_for_each(|count| count.check()));
        if result.is_err() {
            self.retention.quarantine();
        }
        result
    }
}

pub(super) fn checked(done: Done, draws: &[DrawObjects], retention: &Retention) -> Done {
    if !draws.iter().any(|draw| draw.rectangles.is_some()) {
        return done;
    }
    let counts = draws
        .iter()
        .filter_map(|draw| draw.rectangles.clone())
        .collect();
    Done::new(
        Arc::new(Checked {
            done,
            counts,
            retention: retention.clone(),
        }),
        0,
    )
}
