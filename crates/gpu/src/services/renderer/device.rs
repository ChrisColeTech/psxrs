//! How a `DeviceRenderer` is made (`mod.rs` holds what it is and what a draw becomes), and
//! what it keeps across runs (`docs/waves/W3c.md`).

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use super::DeviceRenderer;
use super::compute_state;
use super::float_pairs;
use super::gfx10;
use super::kept_tables;
use super::modules::Modules;
use super::watch;
use crate::constants::cache::KEPT_PIPELINES as KEPT;
use crate::constants::cache::PIPELINE_WORKERS;
use crate::constants::cache::{CACHE_SAVE_SECONDS, KIND_DRAW_MODULE, KIND_WAVE_MODULE};
use crate::model::Error;
use crate::model::gfx10::surfaces::Rendered;
use crate::services::module_store::ModuleStore;
use crate::services::phases::{MADE, TRANSLATING};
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
        modules.rounds_each_operation = context.rounds_each_operation;
        let mut gfx10_modules = gfx10::modules::Modules::default();
        gfx10_modules.rounds_each_operation = context.rounds_each_operation;
        let mut compute = compute_state::DispatchState::new(Arc::clone(context));
        compute.store = store.clone();
        compute.wave_bank = Some(Arc::clone(&waves));
        let kept = Kept {
            store,
            pipelines,
            waves,
        };
        kept.preload(context);
        kept.save_while_made(context);
        let mut recorder = super::recorder::Recorder::new(device)?;
        Ok(Self {
            binds: super::binds::Binds::new(&mut recorder)?,
            recorder,
            modules,
            gfx10_modules,
            float_pairs: float_pairs::FloatPairs::new(context.format_features(float_pairs::FORMAT)),
            rendered: Rendered::default(),
            cleared: gfx10::htile::Cleared::default(),
            preserves_special_floats: context.supported.preserves_special_floats,
            rounds_each_operation: context.rounds_each_operation,
            tables: kept_tables::KeptTables::default(),
            compute,
            boundary: super::draw_settle::Boundary::configured(
                std::env::var("PSXRS_DIAG_DRAW_SETTLE").ok().as_deref(),
            ),
            watch: watch::Watch::default(),
            gds_draws: false,
            kept,
        })
    }

    /// What the store and the banks have done, for the run's log.
    pub fn kept_lines(&self) -> Vec<String> {
        let store = self.kept.store.iter().map(|store| store.line());
        let translating = Duration::from_nanos(TRANSLATING.load(Ordering::Relaxed));
        let translated = format!(
            "translation: {} modules translated in {:.0} ms, {} pipelines made",
            MADE[0].load(Ordering::Relaxed),
            translating.as_secs_f64() * 1000.0,
            MADE[1].load(Ordering::Relaxed)
        );
        let banks = [
            translated,
            self.kept.pipelines.line(),
            self.kept.waves.line(),
        ];
        let boundary = self.boundary.as_ref().map(|it| it.line());
        store.chain(banks).chain(boundary).collect()
    }
}

impl Kept {
    /// On a thread of its own, so the guest boots meanwhile: reads the kept modules in, and
    /// queues every kept pipeline's build behind the ones draws ask for, once the pipeline
    /// cache holds its file (so a kept pipeline is found there, not compiled again).
    fn preload(&self, context: &Arc<Context>) {
        let Some(store) = self.store.clone() else {
            return;
        };
        let (pipelines, waves) = (Arc::clone(&self.pipelines), Arc::clone(&self.waves));
        let context = Arc::clone(context);
        let started = std::thread::Builder::new()
            .name("module-store-boot".to_owned())
            .spawn(move || {
                let start = Instant::now();
                let modules = store.preload(&[KIND_DRAW_MODULE, KIND_WAVE_MODULE]);
                context.wait_pipeline_cache();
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

    /// Saves the device's pipeline cache every few seconds while new pipelines are made, so a
    /// run that ends without a clean close keeps them too (a test run's `quit` ends the
    /// process while the window closes). Until the device is gone.
    fn save_while_made(&self, context: &Arc<Context>) {
        if self.store.is_none() {
            return;
        }
        let context = Arc::downgrade(context);
        let started = std::thread::Builder::new()
            .name("pipeline-cache-save".to_owned())
            .spawn(move || {
                let mut saved = 0;
                loop {
                    std::thread::sleep(Duration::from_secs(CACHE_SAVE_SECONDS));
                    let Some(context) = context.upgrade() else {
                        return;
                    };
                    let made = MADE[1].load(Ordering::Relaxed);
                    if made == saved {
                        continue;
                    }
                    match context.save_pipeline_cache() {
                        Ok(_) => saved = made,
                        Err(error) => eprintln!("pipeline cache not saved: {error}"),
                    }
                }
            });
        if let Err(error) = started {
            eprintln!("pipeline cache: saved only at close: {error}");
        }
    }
}
