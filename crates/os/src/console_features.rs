//! Permissions a title sets on console features psxrs does not have: broadcasting
//! (libSceGameLiveStreaming), the system's screenshots (libSceScreenShot), Share Play
//! (libSceSharePlay) and the system's video recording (libSceVideoRecording). Each of these
//! calls takes its arguments by value or reads a structure, writes nothing back, and answers 0;
//! with no broadcast, capture or share session on this host there is nothing for the permission
//! to act on, so answering 0 is the whole caller-visible behaviour. A call of these libraries
//! that writes an answer (a status, a count) is not here and stays unimplemented by name.
//! reference-matched: shadPS4Plus `game_live_streaming/gamelivestreaming.cpp:47-50, 89-92,
//! 109-112, 189-192`, `screenshot/screenshot.cpp` (enable, disable, the two setters),
//! `share_play/shareplay.cpp` (set prohibition, terminate): all answer `ORBIS_OK` and touch no
//! argument. `sceVideoRecordingSetInfo` has no reference body; it is the same kind of call
//! (an info id, a buffer the system reads, a size).

mod razor;

use std::sync::Arc;

use crate::{Registry, RegistryError, Value};

/// Library, NID, name, argument count.
const CALLS: [(&str, &str, &str, usize); 10] = [
    (
        "libSceGameLiveStreaming",
        "kvYEw2lBndk",
        "sceGameLiveStreamingInitialize",
        1,
    ),
    (
        "libSceGameLiveStreaming",
        "9yK6Fk8mKOQ",
        "sceGameLiveStreamingTerminate",
        0,
    ),
    (
        "libSceGameLiveStreaming",
        "dWM80AX39o4",
        "sceGameLiveStreamingEnableLiveStreaming",
        1,
    ),
    ("libSceScreenShot", "2xxUtuC-RzE", "sceScreenShotEnable", 0),
    ("libSceScreenShot", "tIYf0W5VTi8", "sceScreenShotDisable", 0),
    (
        "libSceScreenShot",
        "G7KlmIYFIZc",
        "sceScreenShotSetParam",
        1,
    ),
    (
        "libSceScreenShot",
        "73WQ4Jj0nJI",
        "sceScreenShotSetOverlayImageWithOrigin",
        4,
    ),
    (
        "libSceSharePlay",
        "co2NCj--pnc",
        "sceSharePlaySetProhibition",
        1,
    ),
    ("libSceSharePlay", "UaLjloJinow", "sceSharePlayTerminate", 0),
    (
        "libSceVideoRecording",
        "Fc8qxlKINYQ",
        "sceVideoRecordingSetInfo",
        3,
    ),
];

pub(crate) fn register(registry: &mut Registry) -> Result<(), RegistryError> {
    for (library, nid, name, arity) in CALLS.into_iter().chain(razor::CALLS) {
        registry.register_with_arity(
            library,
            nid,
            name,
            arity,
            Arc::new(|_| Ok(Value::Integer(0))),
        )?;
    }
    Ok(())
}
