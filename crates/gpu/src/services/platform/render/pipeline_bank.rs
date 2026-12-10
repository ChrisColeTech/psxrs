//! Draw pipelines built off the command thread (docs/16 §6.4, `docs/waves/W3c.md`):
//!
//! - **Ahead of the draw.** The command thread asks for a draw's pipeline as it queues the
//!   draw (`ask_for`), up to 640 draws before the recorder reaches it; a worker builds it.
//! - **At the draw (D3).** The recorder takes it (`take`): a pipeline being built is waited
//!   for, one not yet started is built there and then. A draw is never skipped or drawn with
//!   another pipeline.
//! - **At boot.** Every key an earlier run kept is built on the workers (`preload`), oldest
//!   first, behind any a draw has asked for. A key is kept (`pipeline_codec.rs`) once, on a
//!   worker, the first time a run builds it.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Weak};

use super::layouts::Pipeline;
use super::pipeline_codec;
use super::pipeline_key::PipelineKey;
use crate::constants::cache::{KIND_PIPELINE, KIND_SPIRV};
use crate::model::Error;
use crate::model::cache_record::key_of;
use crate::services::kept::Shared;
use crate::services::module_store::ModuleStore;
use crate::services::phases::pipeline_created;
use crate::services::platform::context::Context;
use crate::services::renderer::request::DrawRequest;
use crate::services::single_flight::Flight;
use crate::services::worker_pool::WorkerPool;

pub(crate) struct PipelineBank {
    context: Arc<Context>,
    flight: Flight<PipelineKey, Pipeline>,
    pool: Arc<WorkerPool>,
    store: Option<Arc<ModuleStore>>,
    /// Asked for ahead, built on a worker, built at the draw, read at boot.
    counts: [AtomicU64; 4],
}

fn words_bytes(words: &[u32]) -> Vec<u8> {
    words.iter().flat_map(|word| word.to_le_bytes()).collect()
}

impl PipelineBank {
    /// A bank that keeps at most `limit` built pipelines (`KEPT_PIPELINES` in a run), the
    /// least used let go first.
    pub fn new(
        context: &Arc<Context>,
        pool: Arc<WorkerPool>,
        store: Option<Arc<ModuleStore>>,
        limit: usize,
    ) -> Arc<Self> {
        Arc::new(Self {
            context: Arc::clone(context),
            flight: Flight::new(limit),
            pool,
            store,
            counts: Default::default(),
        })
    }

    fn create(&self, key: &PipelineKey) -> Result<Pipeline, Error> {
        pipeline_created();
        Pipeline::create(&self.context, key)
    }

    /// Queues `key`'s build unless it is built, being built or queued.
    fn ask(self: &Arc<Self>, key: PipelineKey, soon: bool) {
        if self.pool.threads() == 0 || !self.flight.queue(key.clone()) {
            return;
        }
        let bank: Weak<Self> = Arc::downgrade(self);
        self.pool.submit(soon, move || {
            if let Some(bank) = bank.upgrade() {
                bank.build_queued(key);
            }
        });
    }

    /// The command thread's ask for a queued draw's pipeline. The key's feedback layouts are
    /// the recorder's to know (`pipeline_key::feedback`); a draw whose differ is built then.
    pub fn ask_for(self: &Arc<Self>, request: &DrawRequest) {
        self.counts[0].fetch_add(1, Ordering::Relaxed);
        self.ask(PipelineKey::new(request), true);
    }

    fn build_queued(self: &Arc<Self>, key: PipelineKey) {
        if !self.flight.start(&key) {
            return;
        }
        match self.create(&key) {
            Ok(pipeline) => {
                self.counts[1].fetch_add(1, Ordering::Relaxed);
                self.flight.done(key.clone(), pipeline);
                self.keep(&key);
            }
            // The draw builds it again, and its error names what failed.
            Err(_) => self.flight.failed(&key),
        }
    }

    /// The draw's pipeline: one built at once, one being built when it is, and otherwise the
    /// one built here.
    pub(super) fn take(self: &Arc<Self>, key: PipelineKey) -> Result<Arc<Pipeline>, Error> {
        let (pipeline, built) = self.flight.get_or_build(&key, |key| self.create(key))?;
        if built {
            self.counts[2].fetch_add(1, Ordering::Relaxed);
            let bank = Arc::downgrade(self);
            self.pool.submit(false, move || {
                if let Some(bank) = bank.upgrade() {
                    bank.keep(&key);
                }
            });
        }
        Ok(pipeline)
    }

    /// Keeps the key for the next boot, unless a record of it is there: its modules' words
    /// once each, then the key naming them.
    fn keep(&self, key: &PipelineKey) {
        let Some(store) = &self.store else {
            return;
        };
        let mut failed = None;
        let mut name = |words: &[u32]| {
            let bytes = words_bytes(words);
            let name = key_of(&[&bytes]);
            if !store.holds(KIND_SPIRV, name) {
                failed = failed.take().or(store.keep(KIND_SPIRV, name, &bytes).err());
            }
            name
        };
        let probe = pipeline_codec::encode(0, key, &mut name);
        let name = key_of(&[&probe]);
        if !store.holds(KIND_PIPELINE, name) {
            let order = std::time::UNIX_EPOCH
                .elapsed()
                .map_or(0, |it| it.as_nanos() as u64);
            let payload =
                pipeline_codec::encode(order, key, &mut |words| key_of(&[&words_bytes(words)]));
            failed = failed.or(store.keep(KIND_PIPELINE, name, &payload).err());
        }
        if let Some(error) = failed {
            eprintln!("pipeline not kept: {error}");
        }
    }

    /// Queues every kept key's build, oldest first, behind any a draw asks for; the count.
    pub fn preload(self: &Arc<Self>) -> usize {
        let Some(store) = &self.store else {
            return 0;
        };
        let mut modules: HashMap<[u8; 32], Shared<u32>> = HashMap::new();
        let mut load = |name: [u8; 32]| {
            if let Some(words) = modules.get(&name) {
                return Ok(words.clone());
            }
            let bytes = store
                .fetch(KIND_SPIRV, name)
                .ok_or("a module's words are gone")?;
            let words: Vec<u32> = bytes
                .as_chunks::<4>()
                .0
                .iter()
                .map(|it| u32::from_le_bytes(*it))
                .collect();
            let words = Shared::from(words);
            modules.insert(name, words.clone());
            Ok::<_, String>(words)
        };
        let mut keys = Vec::new();
        for (name, payload) in store.records(KIND_PIPELINE) {
            match pipeline_codec::decode(&payload, &mut load) {
                Ok(key) => keys.push(key),
                Err(why) => eprintln!("kept pipeline {:02x?} not built: {why}", &name[..4]),
            }
        }
        keys.sort_by_key(|(order, _)| *order);
        let count = keys.len();
        self.counts[3].fetch_add(count as u64, Ordering::Relaxed);
        keys.into_iter().for_each(|(_, key)| self.ask(key, false));
        count
    }

    /// What the bank did, for the run's log.
    pub fn line(&self) -> String {
        let [asked, ahead, at_draw, read] =
            self.counts.each_ref().map(|it| it.load(Ordering::Relaxed));
        format!(
            "pipelines: {asked} asked ahead, {ahead} built on workers, {at_draw} built at the \
             draw, {read} read at boot, {} waiting",
            self.pool.waiting()
        )
    }
}

#[cfg(test)]
#[path = "tests/pipeline_codec.rs"]
mod tests;
