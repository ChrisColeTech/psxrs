//! Silent audio: which host the ports play on, and that nothing else in the workspace can reach
//! an audio device. No test here opens one.
#![allow(clippy::expect_used)]

mod support;

use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use os::{AudioHost, AudioSink, AudioUse, Registry, RegistryError};
use support::{fixture_memory, fixture_registry, query};

const LIBRARY: &str = "libSceAudioOut";
const INIT: &str = "JfEPXVxhFqA";
const OPEN: &str = "ekNvsT22rsY";
const OUTPUT: &str = "QOQtbeDqsT4";
/// Main, background music, voice, personal, controller speaker, and the two special ones.
const PORT_TYPES: [u64; 7] = [0, 1, 2, 3, 4, 126, 127];
const S16_STEREO: u64 = 1;
const BUFFER: u64 = 0x1000;

/// A pretend device host: how often a device would have been opened.
#[derive(Default)]
struct Devices(AtomicUsize);

struct NoSound;

impl AudioSink for NoSound {
    fn write(&mut self, _: &[i16]) -> Result<(), RegistryError> {
        Ok(())
    }
}

impl AudioHost for Devices {
    fn open(&self, _: u32, _: u16) -> Result<Box<dyn AudioSink>, RegistryError> {
        self.0.fetch_add(1, Ordering::SeqCst);
        Ok(Box::new(NoSound))
    }
}

/// Opens a port of every type through a whole kernel's registration.
fn open_every_port(audio: Arc<dyn AudioHost>, frames: u64) -> Registry {
    let mut registry = Registry::default();
    os::register_kernel_with(&mut registry, 0x1_2000_0000, audio).expect("kernel");
    let memory = fixture_memory(16);
    assert_eq!(query(&registry, LIBRARY, INIT, vec![], &memory), 0);
    for (index, kind) in PORT_TYPES.into_iter().enumerate() {
        let arguments = vec![0x1000_0000, kind, 0, frames, 48_000, S16_STEREO];
        let handle = query(&registry, LIBRARY, OPEN, arguments, &memory);
        assert_eq!(handle, index as u64 + 1, "port type {kind}");
    }
    registry
}

/// Every port type, the controller speaker and voice too, opens on the host that was given.
#[test]
fn every_port_type_plays_on_the_given_host() {
    let devices = Arc::new(Devices::default());
    open_every_port(Arc::clone(&devices) as Arc<dyn AudioHost>, 256);
    assert_eq!(devices.0.load(Ordering::SeqCst), PORT_TYPES.len());
}

/// The normal registration has the same audio functions, and opens nothing by itself.
#[test]
fn the_normal_registration_has_the_same_functions() {
    let mut given = Registry::default();
    let devices = Arc::new(Devices::default());
    os::register_kernel_with(&mut given, 0x1_2000_0000, devices.clone()).expect("kernel");
    let normal = fixture_registry();
    for nid in [INIT, OPEN, OUTPUT] {
        assert!(normal.contains(LIBRARY, nid) && given.contains(LIBRARY, nid));
    }
    assert_eq!(devices.0.load(Ordering::SeqCst), 0);
}

/// The silent host takes a title's buffers, counts them, and never faster than they would play.
#[test]
fn silent_ports_are_counted_and_paced() {
    AudioUse::take();
    let registry = open_every_port(os::silent_audio(), 2048);
    let memory = fixture_memory(16_384);
    let start = Instant::now();
    for _ in 0..4 {
        let played = query(&registry, LIBRARY, OUTPUT, vec![5, BUFFER], &memory);
        assert_eq!(played, 4096, "frames times channels");
    }
    // Four buffers of 42.7 ms, two of which may still wait.
    assert!(start.elapsed() >= Duration::from_micros(85_333));
    let used = AudioUse::take();
    assert_eq!(used.opened, PORT_TYPES.len() as u64);
    assert_eq!((used.buffers, used.silent), (4, 4));
    // A gap is a buffer that found the device run dry; a host that stalls between calls (a
    // hosted CI runner does) makes a real one, so only the later three buffers can count.
    assert!(used.empty <= 3, "gaps {}", used.empty);
    assert_eq!(used.milliseconds, 170);
    assert!(os::silent_audio().open(0, 2).is_err());
    assert!(os::silent_audio().open(48_000, 0).is_err());
}

/// Files under `folder` that name any Windows interface that can make a sound. Other tests make
/// and remove scratch folders under `crates/` while this walks, so an entry gone by the time it
/// is read is skipped: a file that no longer exists holds no source.
fn sound_users(folder: &Path, found: &mut Vec<String>) {
    const INTERFACES: [&str; 12] = [
        "waveOutOpen",
        "midiOut",
        "PlaySound",
        "MessageBeep",
        "Beep(",
        "IAudioClient",
        "IMMDevice",
        "IMFMediaEngine",
        "MFCreateAudioRenderer",
        "MFCreateMediaSession",
        "DirectSoundCreate",
        "XAudio2Create",
    ];
    let gone = |error: &std::io::Error| error.kind() == std::io::ErrorKind::NotFound;
    let entries = match std::fs::read_dir(folder) {
        Err(error) if gone(&error) => return,
        entries => entries.expect("folder"),
    };
    for entry in entries {
        let path = match entry {
            Err(error) if gone(&error) => continue,
            entry => entry.expect("entry").path(),
        };
        if path.is_dir() {
            if path.file_name().is_some_and(|name| name != "tests") {
                sound_users(&path, found);
            }
        } else if path.extension().is_some_and(|kind| kind == "rs") {
            let text = match std::fs::read_to_string(&path) {
                Err(error) if gone(&error) => continue,
                text => text.expect("source"),
            };
            if INTERFACES.iter().any(|name| text.contains(name)) {
                found.push(path.display().to_string().replace('\\', "/"));
            }
        }
    }
}

/// Movies decode into the title's memory and Ngs2 renders into it: both reach a device only as
/// a port's buffers. A new way to make a sound fails here until silent audio covers it.
#[test]
fn only_the_audio_out_device_can_make_a_sound() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut found = Vec::new();
    sound_users(&crates, &mut found);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].ends_with("os/src/services/platform/audio.rs"));
}
