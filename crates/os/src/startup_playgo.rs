//! PlayGo over `/app0/sce_sys/playgo-chunk.dat`: Initialize reads the chunk table through the VFS
//! (a title without the file initializes and then answers "does not use PlayGo"), one handle (1)
//! is opened over it, and every chunk is installed (a dump is complete). The language mask starts
//! as the system language's bit; the install speed is settable, and Suspended returns to Trickle
//! after 30 s. Checks and their order: shadPS4Plus `src/core/libraries/playgo/playgo.cpp:28-386`,
//! error values `playgo_types.h:47-63` (reference-matched). Where shadPS4 reads an uninitialized
//! state, NOT_INITIALIZED is returned instead.

use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Instant;

use package::formats::playgo::{self, PlayGo};

use crate::{Args, Registry, RegistryError, Value, Vfs};

const LIBRARY: &str = "libScePlayGo";
pub(crate) const HANDLE: u64 = 1;
const CHUNK_FILE: &str = "/app0/sce_sys/playgo-chunk.dat";
/// Checked before the table is read whole: real ones are a few kilobytes.
const CHUNK_FILE_LIMIT: u64 = 16 << 20;
/// `OrbisPlayGoInitParams`: buffer address (u64), buffer size (u32), reserved (u32).
const INIT_PARAMS: usize = 16;
const MINIMUM_BUFFER: u64 = 0x20_0000;
const LANGUAGES: u64 = 48;
pub(crate) const TRICKLE: u32 = 1;
pub(crate) const INVALID_ARGUMENT: u64 = 0x80b2_0004;
pub(crate) const NOT_INITIALIZED: u64 = 0x80b2_0005;
const ALREADY_INITIALIZED: u64 = 0x80b2_0006;
pub(crate) const BAD_HANDLE: u64 = 0x80b2_0009;
pub(crate) const BAD_POINTER: u64 = 0x80b2_000a;
pub(crate) const BAD_SIZE: u64 = 0x80b2_000b;
pub(crate) const NOT_SUPPORTED: u64 = 0x80b2_000e;

/// The initialized library: the chunk table, the language mask and the install speed.
pub(crate) struct PlayGoState {
    pub table: PlayGo,
    pub language_mask: u64,
    pub speed: u32,
    pub speed_set: Instant,
}

#[derive(Clone, Default)]
pub(crate) struct Shared(Arc<Mutex<Option<PlayGoState>>>);

impl Shared {
    pub(crate) fn lock(
        &self,
        name: &'static str,
    ) -> Result<MutexGuard<'_, Option<PlayGoState>>, RegistryError> {
        self.0
            .lock()
            .map_err(|_| RegistryError::new(name, "PlayGo state", "lock poisoned"))
    }
}

/// Registers the PlayGo calls over `vfs`, answering for system language `language`.
pub fn register_playgo(
    registry: &mut Registry,
    vfs: Vfs,
    language: u32,
) -> Result<(), RegistryError> {
    let shared = Shared::default();
    let state = shared.clone();
    let mask = language_mask(language);
    registry.register(
        LIBRARY,
        "ts6GlZOKRrE",
        "scePlayGoInitialize",
        Arc::new(move |args| initialize(args, &vfs, &state, mask)),
    )?;
    let state = shared.clone();
    registry.register(
        LIBRARY,
        "MPe0EeBGM-E",
        "scePlayGoTerminate",
        Arc::new(move |_| {
            let mut guard = state.lock("scePlayGoTerminate")?;
            Ok(Value::Integer(if guard.take().is_some() {
                0
            } else {
                NOT_INITIALIZED
            }))
        }),
    )?;
    let state = shared.clone();
    registry.register(
        LIBRARY,
        "M1Gma1ocrGE",
        "scePlayGoOpen",
        Arc::new(move |args| {
            let output = args.integer(0).unwrap_or(0);
            if output == 0 {
                return Ok(Value::Integer(BAD_POINTER));
            }
            if args.integer(1).unwrap_or(0) != 0 {
                return Ok(Value::Integer(INVALID_ARGUMENT));
            }
            let guard = state.lock("scePlayGoOpen")?;
            let Some(current) = guard.as_ref() else {
                return Ok(Value::Integer(NOT_INITIALIZED));
            };
            if current.table.file_size == 0 {
                return Ok(Value::Integer(NOT_SUPPORTED));
            }
            args.write_memory(output, &(HANDLE as u32).to_le_bytes())?;
            Ok(Value::Integer(0))
        }),
    )?;
    let state = shared.clone();
    registry.register(
        LIBRARY,
        "Uco1I0dlDi8",
        "scePlayGoClose",
        Arc::new(move |args| with_handle(args, &state, "scePlayGoClose", None, |_| Ok(0))),
    )?;
    crate::startup_playgo_settings::register(registry, &shared)?;
    crate::startup_playgo_chunks::register(registry, &shared)
}

fn initialize(
    args: &dyn Args,
    vfs: &Vfs,
    state: &Shared,
    mask: u64,
) -> Result<Value, RegistryError> {
    let pointer = args.integer(0).unwrap_or(0);
    if pointer == 0 {
        return Ok(Value::Integer(BAD_POINTER));
    }
    let mut params = [0u8; INIT_PARAMS];
    args.read_memory(pointer, &mut params)?;
    let buffer = u64::from_le_bytes(params[..8].try_into().unwrap_or_default());
    let size = u32::from_le_bytes(params[8..12].try_into().unwrap_or_default());
    if buffer == 0 {
        return Ok(Value::Integer(BAD_POINTER));
    }
    if u64::from(size) < MINIMUM_BUFFER {
        return Ok(Value::Integer(BAD_SIZE));
    }
    let mut guard = state.lock("scePlayGoInitialize")?;
    if guard.is_some() {
        return Ok(Value::Integer(ALREADY_INITIALIZED));
    }
    let failed = |error: String| RegistryError::new("scePlayGoInitialize", CHUNK_FILE, error);
    let table = match vfs.open(CHUNK_FILE)? {
        None => PlayGo::default(),
        Some(mut file) => {
            let size = file.size().map_err(failed)?;
            if size > CHUNK_FILE_LIMIT {
                return Err(failed(format!("{size} bytes is not a chunk table")));
            }
            let mut bytes = vec![0u8; size as usize];
            let read = file.read_at(0, &mut bytes).map_err(failed)?;
            bytes.truncate(read);
            playgo::parse(CHUNK_FILE, &bytes).map_err(|error| failed(error.to_string()))?
        }
    };
    *guard = Some(PlayGoState {
        table,
        language_mask: mask,
        speed: TRICKLE,
        speed_set: Instant::now(),
    });
    Ok(Value::Integer(0))
}

/// The language mask bit of system language `language`: bit 63 for language 0, none past 47.
pub(crate) fn language_mask(language: u32) -> u64 {
    if u64::from(language) < LANGUAGES {
        1 << (63 - language)
    } else {
        0
    }
}

/// Runs `body` for handle 1 on an initialized library, in shadPS4's order: BAD_HANDLE, then the
/// call's own argument `refusal` (a null pointer or a zero count), then NOT_INITIALIZED.
pub(crate) fn with_handle(
    args: &dyn Args,
    state: &Shared,
    name: &'static str,
    refusal: Option<u64>,
    body: impl FnOnce(&mut PlayGoState) -> Result<u64, RegistryError>,
) -> Result<Value, RegistryError> {
    if args.integer(0).unwrap_or(0) as u32 as u64 != HANDLE {
        return Ok(Value::Integer(BAD_HANDLE));
    }
    if let Some(error) = refusal {
        return Ok(Value::Integer(error));
    }
    let mut guard = state.lock(name)?;
    match guard.as_mut() {
        Some(current) => body(current).map(Value::Integer),
        None => Ok(Value::Integer(NOT_INITIALIZED)),
    }
}
