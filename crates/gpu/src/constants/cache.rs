//! The module store (`services/module_store.rs`) and the pipelines built ahead of their draws
//! (`platform/render/pipeline_bank.rs`, `platform/wave_bank.rs`).

include!(concat!(env!("OUT_DIR"), "/translator_version.rs"));

/// A kept record's first bytes, and the layout it has (`formats/cache_record.rs`).
pub const RECORD_MAGIC: &[u8; 8] = b"PSXRSMC1";
pub const RECORD_FORMAT: u32 = 1;
/// A kept record's file extension, and a record being written's.
pub const RECORD_EXTENSION: &str = "bin";
pub const STAGED_EXTENSION: &str = "tmp";
/// The store's folder under the title's cache folder is this, then the version's first bytes
/// in hex: a folder of another version is removed when the store opens.
pub const STORE_PREFIX: &str = "modules-";
pub const STORE_NAME_BYTES: usize = 8;

/// What a record holds (`cache_record::Kind`).
pub const KIND_DRAW_MODULE: u32 = 1;
pub const KIND_WAVE_MODULE: u32 = 2;
pub const KIND_SPIRV: u32 = 3;
pub const KIND_PIPELINE: u32 = 4;
pub const KIND_WAVE_PIPELINE: u32 = 5;

/// Threads that build pipelines. Most of a pipeline's time is the driver's shader compiler,
/// which runs in processes of its own (MoltenVK's `MTLCompilerService`), so these mostly wait.
pub const PIPELINE_WORKERS: usize = 8;
/// How often the device's pipeline cache is saved while new pipelines are made.
pub const CACHE_SAVE_SECONDS: u64 = 5;
/// The most pipelines kept, each with its layouts: enough for every one an earlier run of a
/// title made (First Light's pier route: 850, docs/16 §2.1).
pub const KEPT_PIPELINES: usize = 4096;
