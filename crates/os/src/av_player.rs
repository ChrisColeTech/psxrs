//! `libSceAvPlayer`, the system movie player: a title creates a player around its own
//! allocators (and optionally its own file reader and event handler), adds a source, enables
//! streams, starts, and then pulls decoded pictures (NV12, in its own texture memory) and
//! PCM as their time comes. The sixteen functions the DUMPS titles import, and GTA VI's
//! `InitEx` and `JumpToTime` (`init_ex.rs`). Decoding is the
//! host's (`MediaHost`; Media Foundation on Windows) and happens inside the calls: no thread
//! of the library runs, so every call back into the title is made on the calling thread.
//! What the dumps hand it and each decision: docs/waves/X8.md.

mod callbacks;
mod calls;
mod container;
mod edit_list;
mod frames;
mod guest_copy;
mod init_data;
mod init_ex;
mod layout;
mod media;
mod movie;
mod playback;
mod player;

use std::sync::{Arc, Mutex, MutexGuard};

pub use media::{
    AudioBlock, MediaDecoder, MediaHost, MediaStream, OpenError, StreamKind, VideoFrame,
};

use crate::{Args, Registry, RegistryError, Value, Vfs};
use player::Players;

const LIBRARY: &str = "libSceAvPlayer";

/// Milliseconds on the host's clock; playback time is counted on it.
pub type MovieClock = Arc<dyn Fn() -> u64 + Send + Sync>;

/// What every call shares: the players, the host's decoders, the mounts, the clock.
pub(crate) struct Shared {
    players: Mutex<Players>,
    pub(crate) host: Arc<dyn MediaHost>,
    pub(crate) vfs: Vfs,
    clock: MovieClock,
}

impl Shared {
    pub(crate) fn players(&self) -> Result<MutexGuard<'_, Players>, RegistryError> {
        self.players
            .lock()
            .map_err(|_| RegistryError::new(LIBRARY, "players", "lock poisoned"))
    }

    pub(crate) fn now_ms(&self) -> u64 {
        (self.clock)()
    }
}

pub(crate) fn argument(args: &dyn Args, index: usize) -> u64 {
    args.integer(index).unwrap_or(0)
}

type Function = fn(&Shared, &dyn Args) -> Result<u64, RegistryError>;

const FUNCTIONS: [(&str, &str, Function); 18] = [
    ("aS66RI0gGgo", "sceAvPlayerInit", calls::init),
    ("HD1YKVU26-M", "sceAvPlayerPostInit", calls::post_init),
    ("KMcEa+rHsIo", "sceAvPlayerAddSource", calls::add_source),
    ("hdTyRzCXQeQ", "sceAvPlayerStreamCount", calls::stream_count),
    (
        "d8FcbzfAdQw",
        "sceAvPlayerGetStreamInfo",
        calls::stream_info,
    ),
    ("ODJK2sn9w4A", "sceAvPlayerEnableStream", calls::enable),
    ("OVths0xGfho", "sceAvPlayerSetLooping", calls::set_looping),
    ("UbQoYawOsfY", "sceAvPlayerIsActive", calls::is_active),
    ("NkJwDzKmIlw", "sceAvPlayerClose", calls::close),
    ("ET4Gr-Uu07s", "sceAvPlayerStart", playback::start),
    ("ZC17w3vB5Lo", "sceAvPlayerStop", playback::stop),
    ("9y5v+fGN4Wk", "sceAvPlayerPause", playback::pause),
    ("w5moABNwnRY", "sceAvPlayerResume", playback::resume),
    ("o3+RWnHViSg", "sceAvPlayerGetVideoData", frames::video),
    ("JdksQu8pNdQ", "sceAvPlayerGetVideoDataEx", frames::video_ex),
    ("Wnp1OVcrZgk", "sceAvPlayerGetAudioData", frames::audio),
    ("o9eWRkSL+M4", "sceAvPlayerInitEx", init_ex::init_ex),
    (
        "XC9wM+xULz8",
        "sceAvPlayerJumpToTime",
        init_ex::jump_to_time,
    ),
];

/// Registers `libSceAvPlayer` over the host's decoders, files from `vfs`, time from `clock`.
pub fn register_av_player_with(
    registry: &mut Registry,
    vfs: Vfs,
    host: Arc<dyn MediaHost>,
    clock: MovieClock,
) -> Result<(), RegistryError> {
    let shared = Arc::new(Shared {
        players: Mutex::new(Players::default()),
        host,
        vfs,
        clock,
    });
    for (nid, name, function) in FUNCTIONS {
        let shared = Arc::clone(&shared);
        registry.register_with_arity(
            LIBRARY,
            nid,
            name,
            3,
            Arc::new(move |args| function(&shared, args).map(Value::Integer)),
        )?;
    }
    Ok(())
}

/// This machine's movie decoders.
pub fn host_decoders() -> Arc<dyn MediaHost> {
    crate::services::platform::media_host()
}

/// Registers `libSceAvPlayer` over this machine's decoders and its monotonic clock.
pub fn register_av_player(registry: &mut Registry, vfs: Vfs) -> Result<(), RegistryError> {
    let started = std::time::Instant::now();
    let clock: MovieClock = Arc::new(move || started.elapsed().as_millis() as u64);
    register_av_player_with(registry, vfs, host_decoders(), clock)
}
