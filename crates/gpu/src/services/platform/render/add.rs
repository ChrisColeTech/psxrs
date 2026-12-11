//! Recording one draw into the open batch (`render/mod.rs`): its objects, data, checks and
//! the commands the device records for it.

use super::RenderDevice;
use super::record;
use super::samples::Samples;
use crate::model::Error;
use crate::services::phases::{Phase, timed};
use crate::services::renderer::request::DrawRequest;

impl RenderDevice {
    /// Adds a draw after the ones already recorded; `counted` makes its samples countable.
    pub(super) fn add(&mut self, request: &DrawRequest, counted: Option<u64>) -> Result<(), Error> {
        self.commands.check()?;
        self.retention.check()?;
        self.held.descriptors.check()?;
        self.stored_made.clear();
        let made = self.stored_images(request)?;
        let images: Vec<(crate::services::renderer::request::StoredKey, _)> =
            made.iter().map(|(_, key, image)| (*key, image)).collect();
        let (mut objects, load) = self.objects(request, &images)?;
        // The draw's Global Data Share is the console's own persistent memory (the one buffer a
        // dispatch also binds, `DispatchState::gds_buffer`). Its append counter is not zeroed
        // here or by any host command: the guest initializes it, and the value the guest left
        // must survive across draws, batches and flips (docs/waves/M7.md §22).
        if counted.is_some() {
            objects.samples = Samples::create(&self.context)?;
        }
        objects.counted = counted;
        record::check(request, &objects, &self.targets)?;
        let recorded = timed(Phase::Draws, || {
            let buffer = self.batch.record(&mut self.commands)?;
            let (device, targets) = (&self.context.device, &mut self.targets);
            let pass = &mut self.batch.pass;
            let recorded = record::draw(device, buffer, request, &objects, targets, pass);
            if recorded.is_ok() {
                self.held.parts.shared.add(&objects.parts);
            }
            // Even after an error, the commands that were recorded use them.
            self.batch.hold(objects, load);
            recorded
        });
        self.stored_made = made;
        recorded
    }
}
