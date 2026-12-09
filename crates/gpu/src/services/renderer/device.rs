//! How a `DeviceRenderer` is made (`mod.rs` holds what it is and what a draw becomes).

use std::sync::Arc;

use super::DeviceRenderer;
use super::compute_state;
use super::float_pairs;
use super::gfx10;
use super::kept_tables;
use super::modules::Modules;
use super::pool::Pool;
use super::watch;
use crate::model::Error;
use crate::model::gfx10::surfaces::Rendered;
use crate::services::platform::{Context, RenderDevice};

impl DeviceRenderer {
    pub fn create(context: &Arc<Context>) -> Result<Self, Error> {
        Ok(Self {
            recorder: super::recorder::Recorder::new(RenderDevice::create(context)?)?,
            modules: Modules::new(context.supported.preserves_special_floats),
            gfx10_modules: gfx10::modules::Modules::default(),
            float_pairs: float_pairs::FloatPairs::new(context.format_features(float_pairs::FORMAT)),
            rendered: Rendered::default(),
            cleared: gfx10::htile::Cleared::default(),
            preserves_special_floats: context.supported.preserves_special_floats,
            pool: Pool::default(),
            tables: kept_tables::KeptTables::default(),
            compute: compute_state::DispatchState::new(Arc::clone(context)),
            watch: watch::Watch::default(),
            live_reads: false,
        })
    }
}
