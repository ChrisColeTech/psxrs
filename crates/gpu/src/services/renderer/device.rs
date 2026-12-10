//! How a `DeviceRenderer` is made (`mod.rs` holds what it is and what a draw becomes), and
//! what it keeps across runs (`docs/waves/W3c.md`).

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

use super::DeviceRenderer;
use super::compute_state;
use super::float_pairs;
use super::gfx10;
use super::kept_tables;
use super::modules::Modules;
use super::pool::Pool;
use super::watch;
use crate::constants::cache::KEPT_PIPELINES as KEPT;
use crate::constants::cache::{KIND_DRAW_MODULE, KIND_WAVE_MODULE, PIPELINE_WORKERS};
use crate::model::Error;
use crate::model::gfx10::surfaces::Rendered;
use crate::services::module_store::ModuleStore;
use crate::services::platform::{Context, PipelineBank, RenderDevice, WaveBank};
use crate::services::worker_pool::WorkerPool;

/// The module store and the banks of pipelines built off the command thread.
pub(super) struct Kept {
    store: Option<Arc<ModuleStore>>,
    pipelines: Arc<PipelineBank>,
    waves: Arc<WaveBank>,
}

impl DeviceRenderer {
    /// Pipelines built ahead of their draws on workers. With the title's pipeline cache file,
    /// the module store beside it: modules kept across runs, and every pipeline an earlier run
    /// made built from boot.
    pub fn create(context: &Arc<Context>, pipeline_cache: &Option<PathBuf>) -> Result<Self, Error> {
        let store = ModuleStore::beside(pipeline_cache.as_deref());
        let pool = Arc::new(WorkerPool::new(PIPELINE_WORKERS, "pipelines"));
        let pipelines = PipelineBank::new(context, Arc::clone(&pool), store.clone(), KEPT);
        let waves = WaveBank::new(context, pool, store.clone());
        let device = RenderDevice::create(context)?.with_pipelines(Arc::clone(&pipelines));
        let mut modules = Modules::new(context.supported.preserves_special_floats);
        modules.store = store.clone();
        let mut compute = compute_state::DispatchState::new(Arc::clone(context));
        compute.store = store.clone();
        compute.wave_bank = Some(Arc::clone(&waves));
        let kept = Kept {
            store,
            pipelines,
            waves,
        };
        kept.preload();
        Ok(Self {
            recorder: super::recorder::Recorder::new(device)?,
            modules,
            gfx10_modules: gfx10::modules::Modules::default(),
            float_pairs: float_pairs::FloatPairs::new(context.format_features(float_pairs::FORMAT)),
            rendered: Rendered::default(),
            cleared: gfx10::htile::Cleared::default(),
            preserves_special_floats: context.supported.preserves_special_floats,
            pool: Pool::default(),
            tables: kept_tables::KeptTables::default(),
            compute,
            watch: watch::Watch::default(),
            live_reads: false,
            kept,
        })
    }

    /// What the store and the banks have done, for the run's log.
    pub fn kept_lines(&self) -> Vec<String> {
        let store = self.kept.store.iter().map(|store| store.line());
        let banks = [self.kept.pipelines.line(), self.kept.waves.line()];
        store.chain(banks).collect()
    }
}

impl Kept {
    /// On a thread of its own, so the guest boots meanwhile: reads the kept modules in, and
    /// queues every kept pipeline's build behind the ones draws ask for.
    fn preload(&self) {
        let Some(store) = self.store.clone() else {
            return;
        };
        let (pipelines, waves) = (Arc::clone(&self.pipelines), Arc::clone(&self.waves));
        let started = std::thread::Builder::new()
            .name("module-store-boot".to_owned())
            .spawn(move || {
                let start = Instant::now();
                let modules = store.preload(&[KIND_DRAW_MODULE, KIND_WAVE_MODULE]);
                let (pipelines, waves) = (pipelines.preload(), waves.preload());
                eprintln!(
                    "module store {}: {modules} modules read, {pipelines} pipelines and {waves} \
                     wave pipelines queued in {:.0} ms",
                    store.folder().display(),
                    start.elapsed().as_secs_f64() * 1000.0
                );
            });
        if let Err(error) = started {
            eprintln!("module store: nothing read at boot: {error}");
        }
    }
}
