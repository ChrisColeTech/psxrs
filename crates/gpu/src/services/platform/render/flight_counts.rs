//! What the tests count of the batches in flight (`flight.rs`).
use super::super::RenderDevice;

impl RenderDevice {
    pub(in crate::services::platform::render) fn overlap_counts(&self) -> (u64, u64, usize) {
        let first = self.held.descriptors.counts;
        let mut result = (first.created, first.destroyed, self.held.memory.made);
        for other in self.flight.slots.others() {
            result.0 += other.descriptors.counts.created;
            result.1 += other.descriptors.counts.destroyed;
            result.2 += other.memory.made;
        }
        result
    }

    /// Whether a batch was sent ahead and not yet retired: nothing has waited for it.
    pub(crate) fn sent_unwaited(&self) -> bool {
        self.flight.slots.in_flight() > 0
    }
}
