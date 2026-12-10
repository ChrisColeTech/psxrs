//! Wave-model pipelines built at boot (`docs/waves/W3c.md`). A dispatch can't be put off until
//! its pipeline is ready, so what helps is having it before the first dispatch: each pipeline
//! a run makes is kept in the module store (its module's words by their SHA-256, and its
//! bindings), and the next boot builds every one on the workers. A dispatch takes the one
//! built for its words and bindings (waiting while it is being built); each is given once,
//! since its descriptor set becomes the taker's (`wave_run.rs`). Any other is made there.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError, Weak};

use ash::vk;

use super::compute_objects::Objects;
use super::context::Context;
use crate::constants::cache::{KIND_SPIRV, KIND_WAVE_PIPELINE};
use crate::model::Error;
use crate::model::cache_record::key_of;
use crate::model::words::{WordReader, WordWriter, words_of};
use crate::services::module_store::ModuleStore;
use crate::services::phases::{in_frame, pipeline_created};
use crate::services::single_flight::Flight;
use crate::services::worker_pool::WorkerPool;

/// Each binding's number, descriptor type and count.
pub(crate) type Kinds = Vec<(u32, vk::DescriptorType, u32)>;
/// The module's words' SHA-256, and its bindings.
type Key = ([u8; 32], Kinds);

pub(crate) struct WaveBank {
    context: Arc<Context>,
    flight: Flight<Key, Mutex<Option<Objects>>>,
    pool: Arc<WorkerPool>,
    store: Option<Arc<ModuleStore>>,
    /// Read at boot, built at boot, given to a dispatch, made at the dispatch.
    counts: [AtomicU64; 4],
}

fn words_bytes(words: &[u32]) -> Vec<u8> {
    words.iter().flat_map(|word| word.to_le_bytes()).collect()
}

fn encode((name, kinds): &Key) -> Vec<u8> {
    let mut out = WordWriter::default();
    out.bytes(name);
    out.count(kinds.len());
    for (binding, kind, count) in kinds {
        [*binding, kind.as_raw() as u32, *count]
            .into_iter()
            .for_each(|it| out.word(it));
    }
    out.into_bytes()
}

fn decode(bytes: &[u8]) -> Result<Key, String> {
    let mut input = WordReader::new(bytes)?;
    let name = input.bytes()?;
    let name = <[u8; 32]>::try_from(name.as_slice()).map_err(|_| "a module name".to_owned())?;
    let count = input.count()?;
    let mut kinds = Vec::with_capacity(count);
    for _ in 0..count {
        let binding = input.word()?;
        let kind = vk::DescriptorType::from_raw(input.word()? as i32);
        kinds.push((binding, kind, input.word()?));
    }
    input.finish()?;
    Ok((name, kinds))
}

impl WaveBank {
    pub fn new(
        context: &Arc<Context>,
        pool: Arc<WorkerPool>,
        store: Option<Arc<ModuleStore>>,
    ) -> Arc<Self> {
        Arc::new(Self {
            context: Arc::clone(context),
            flight: Flight::new(usize::MAX),
            pool,
            store,
            counts: Default::default(),
        })
    }

    fn count(&self, which: usize) {
        self.counts[which].fetch_add(1, Ordering::Relaxed);
    }

    fn create(&self, spirv: &[u32], kinds: &Kinds) -> Result<Objects, Error> {
        pipeline_created();
        Objects::create(&self.context, spirv, kinds)
    }

    /// The pipeline and set for a dispatch of `spirv` with `kinds`.
    pub(super) fn take(self: &Arc<Self>, spirv: &[u32], kinds: &Kinds) -> Result<Objects, Error> {
        let (bytes, start) = (words_bytes(spirv), std::time::Instant::now());
        let key = (key_of(&[&bytes]), kinds.clone());
        if self.flight.holds(&key) {
            let made = |_: &Key| self.create(spirv, kinds).map(|it| Mutex::new(Some(it)));
            let (held, built) = self.flight.get_or_build(&key, made)?;
            if built {
                in_frame("wave pipeline created at its dispatch", start);
            }
            self.flight.forget(&key);
            let taken = held.lock().unwrap_or_else(PoisonError::into_inner).take();
            if let Some(objects) = taken {
                self.count(2);
                return Ok(objects);
            }
        }
        self.count(3);
        let objects = self.create(spirv, kinds)?;
        in_frame("wave pipeline created at its dispatch", start);
        let bank = Arc::downgrade(self);
        self.pool.submit(false, move || {
            if let Some(bank) = bank.upgrade() {
                bank.keep(&key, &bytes);
            }
        });
        Ok(objects)
    }

    fn keep(&self, key: &Key, words: &[u8]) {
        let Some(store) = &self.store else {
            return;
        };
        let payload = encode(key);
        let name = key_of(&[&payload]);
        let mut kept = Ok(());
        if !store.holds(KIND_SPIRV, key.0) {
            kept = store.keep(KIND_SPIRV, key.0, words);
        }
        if kept.is_ok() && !store.holds(KIND_WAVE_PIPELINE, name) {
            kept = store.keep(KIND_WAVE_PIPELINE, name, &payload);
        }
        if let Err(error) = kept {
            eprintln!("wave pipeline not kept: {error}");
        }
    }

    /// Queues every kept pipeline's build behind any other work; the count.
    pub fn preload(self: &Arc<Self>) -> usize {
        let Some(store) = &self.store else {
            return 0;
        };
        let mut count = 0;
        for (_, payload) in store.records(KIND_WAVE_PIPELINE) {
            let Ok(key) = decode(&payload) else {
                continue;
            };
            if self.pool.threads() == 0 || !self.flight.queue(key.clone()) {
                continue;
            }
            count += 1;
            let bank: Weak<Self> = Arc::downgrade(self);
            self.pool.submit(false, move || {
                if let Some(bank) = bank.upgrade() {
                    bank.build_queued(&key);
                }
            });
        }
        self.counts[0].fetch_add(count, Ordering::Relaxed);
        count as usize
    }

    fn build_queued(&self, key: &Key) {
        if !self.flight.start(key) {
            return;
        }
        let bytes = self
            .store
            .as_ref()
            .and_then(|it| it.fetch(KIND_SPIRV, key.0));
        match bytes
            .map(|bytes| words_of(&bytes))
            .map(|words| self.create(&words, &key.1))
        {
            Some(Ok(objects)) => {
                self.count(1);
                self.flight.done(key.clone(), Mutex::new(Some(objects)));
            }
            _ => self.flight.failed(key),
        }
    }

    /// What the bank did, for the run's log.
    pub fn line(&self) -> String {
        let [read, built, given, made] =
            self.counts.each_ref().map(|it| it.load(Ordering::Relaxed));
        format!(
            "wave pipelines: {read} read at boot, {built} built at boot, {given} given to a \
             dispatch, {made} made at the dispatch"
        )
    }
}

#[cfg(test)]
#[path = "tests/wave_bank.rs"]
mod tests;
