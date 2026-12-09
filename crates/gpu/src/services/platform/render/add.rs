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
        // The draw's Global Data Share append counter starts at zero. It is zeroed once for the
        // batch, by the host at a point where nothing on the device uses it (every submission
        // is waited for), never by a command between a dispatch and its wait: such a fill hung
        // Metal twice in the loading draw (docs/waves/M7.md §21).
        if objects.gds.is_some() && !self.gds_zeroed {
            let gds = self
                .held
                .gds
                .as_mut()
                .ok_or_else(|| Error::Driver("the Global Data Share has no buffer".into()))?;
            gds.bytes_mut().fill(0);
            self.gds_zeroed = true;
        }
        if counted.is_some() {
            objects.samples = Samples::create(&self.context)?;
        }
        objects.counted = counted;
        record::check(request, &objects, &self.targets)?;
        let recorded = timed(Phase::Draws, || {
            let buffer = self.batch.record(&mut self.commands)?;
            let (device, targets) = (&self.context.device, &mut self.targets);
            let recorded = record::draw(device, buffer, request, &objects, targets);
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
