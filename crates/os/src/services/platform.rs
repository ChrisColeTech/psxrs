#[cfg(windows)]
mod audio;
#[cfg(windows)]
mod audio_codec;
#[cfg(windows)]
mod audio_codec_buffers;
#[cfg(all(windows, test))]
mod audio_codec_tests;
#[cfg(any(windows, target_os = "macos"))]
mod audio_gone;
#[cfg(target_os = "macos")]
mod audio_macos;
mod counters;
#[cfg(windows)]
mod disk;
#[cfg(target_os = "macos")]
#[path = "platform/disk_macos.rs"]
mod disk;
#[cfg(windows)]
mod local_time;
#[cfg(target_os = "macos")]
#[path = "platform/local_time_macos.rs"]
mod local_time;
#[cfg(windows)]
mod media;
#[cfg(target_os = "macos")]
mod media_macos;
#[cfg(windows)]
mod media_reader;
#[cfg(windows)]
mod media_types;
#[cfg(windows)]
mod random;
#[cfg(target_os = "macos")]
#[path = "platform/random_macos.rs"]
mod random;
#[cfg(windows)]
mod socket_addresses;
#[cfg(target_os = "macos")]
mod socket_addresses_macos;
#[cfg(windows)]
mod socket_wait;
#[cfg(target_os = "macos")]
mod socket_wait_macos;
#[cfg(windows)]
mod sockets;
#[cfg(target_os = "macos")]
#[path = "platform/sockets_macos.rs"]
mod sockets;
#[cfg(not(any(windows, target_os = "macos")))]
#[path = "platform/sockets_absent.rs"]
mod sockets;

pub(crate) use counters::{cpu_times, read_tsc, tsc_frequency};
pub(crate) use sockets::{HostSocket, ready as sockets_ready};

#[cfg(any(windows, target_os = "macos"))]
pub(crate) use local_time::offset_at as zone_offset_at;
#[cfg(any(windows, target_os = "macos"))]
pub(crate) use random::fill as fill_random;

#[cfg(not(any(windows, target_os = "macos")))]
pub(crate) fn zone_offset_at(_utc: i64) -> Result<i64, RegistryError> {
    let reason = "only the Windows and macOS host zone readers exist";
    Err(RegistryError::new("host time zone", "offset", reason))
}

#[cfg(not(any(windows, target_os = "macos")))]
pub(crate) fn fill_random(_: &mut [u8]) -> Result<(), RegistryError> {
    let reason = "only the Windows and macOS random sources exist";
    Err(RegistryError::new("host random", "fill", reason))
}

use std::sync::Arc;

/// This machine's audio decoders for libSceAjm (Media Foundation; elsewhere `ajm::host` says
/// there are none).
#[cfg(windows)]
pub(crate) fn codec_host() -> Arc<dyn crate::ps5_hle::ajm::host::CodecHost> {
    audio_codec::host()
}

/// The bytes that can still be written under the existing host folder `folder`.
#[cfg(any(windows, target_os = "macos"))]
pub(crate) fn free_bytes(folder: &std::path::Path) -> Result<u64, RegistryError> {
    disk::free_bytes(folder)
}

#[cfg(not(any(windows, target_os = "macos")))]
pub(crate) fn free_bytes(folder: &std::path::Path) -> Result<u64, RegistryError> {
    let folder = folder.display().to_string();
    let reason = "only the Windows and macOS free-space queries exist";
    Err(RegistryError::new("host disk", folder, reason))
}

/// This machine's movie decoders (Media Foundation).
#[cfg(windows)]
pub(crate) fn media_host() -> Arc<dyn crate::av_player::MediaHost> {
    media::host()
}

/// This machine's movie decoders (AVFoundation/VideoToolbox).
#[cfg(target_os = "macos")]
pub(crate) fn media_host() -> Arc<dyn crate::av_player::MediaHost> {
    media_macos::host()
}

/// No movie decoder exists for this host yet: opening a movie says so.
#[cfg(not(any(windows, target_os = "macos")))]
pub(crate) fn media_host() -> Arc<dyn crate::av_player::MediaHost> {
    struct NoHost;
    impl crate::av_player::MediaHost for NoHost {
        fn open(
            &self,
            _bytes: Vec<u8>,
        ) -> Result<Box<dyn crate::av_player::MediaDecoder>, crate::av_player::OpenError> {
            Err(crate::av_player::OpenError::Unsupported(
                "only the Windows movie decoder exists".to_owned(),
            ))
        }
    }
    Arc::new(NoHost)
}

use crate::RegistryError;
use crate::audio_out::AudioHost;
use crate::startup_time_zone::HostZone;

/// The machine's default audio device; silent where it is not there (`audio_gone`).
#[cfg(windows)]
pub(crate) fn audio_host() -> Arc<dyn AudioHost> {
    audio_gone::host(audio::host())
}

/// The machine's default audio device; silent where it is not there (`audio_gone`).
#[cfg(target_os = "macos")]
pub(crate) fn audio_host() -> Arc<dyn AudioHost> {
    audio_gone::host(audio_macos::host())
}

/// Whether the machine has an audio output device (`waveOutGetNumDevs`); a session without an
/// audio endpoint, such as a disconnected remote one, has none.
#[cfg(windows)]
pub(crate) fn audio_output_present() -> bool {
    // SAFETY: no arguments; the call only counts devices.
    unsafe { windows_sys::Win32::Media::Audio::waveOutGetNumDevs() > 0 }
}

/// Whether the machine has an audio output device (CoreAudio's default output device).
#[cfg(target_os = "macos")]
pub(crate) fn audio_output_present() -> bool {
    audio_macos::audio_output_present()
}

/// Elsewhere the host's own `open` says whether a port can play.
#[cfg(not(any(windows, target_os = "macos")))]
pub(crate) fn audio_output_present() -> bool {
    true
}

/// No audio sink exists for this host yet: opening a port says so.
#[cfg(not(any(windows, target_os = "macos")))]
pub(crate) fn audio_host() -> Arc<dyn AudioHost> {
    struct NoHost;
    impl AudioHost for NoHost {
        fn open(
            &self,
            _sample_rate: u32,
            _channels: u16,
        ) -> Result<Box<dyn crate::audio_out::AudioSink>, RegistryError> {
            Err(RegistryError::new(
                "host audio",
                "open",
                "only the Windows audio sink exists",
            ))
        }
    }
    Arc::new(NoHost)
}

/// The host's time zone rules as Windows reports them (`GetTimeZoneInformation`): the fields the
/// C runtime's `_tzset` reads.
#[cfg(windows)]
pub(crate) fn host_zone() -> Result<HostZone, RegistryError> {
    use windows_sys::Win32::System::Time::{
        GetTimeZoneInformation, TIME_ZONE_ID_INVALID, TIME_ZONE_INFORMATION,
    };
    /// `winnt.h` `TIME_ZONE_ID_DAYLIGHT`: daylight time is in effect.
    const TIME_ZONE_ID_DAYLIGHT: u32 = 2;
    // SAFETY: TIME_ZONE_INFORMATION is plain data (integers and arrays); all zero is valid.
    let mut info: TIME_ZONE_INFORMATION = unsafe { std::mem::zeroed() };
    // SAFETY: `info` is a valid, writable TIME_ZONE_INFORMATION for the call's duration.
    let period = unsafe { GetTimeZoneInformation(&mut info) };
    if period == TIME_ZONE_ID_INVALID {
        return Err(RegistryError::new(
            "gettimeofday",
            "GetTimeZoneInformation",
            std::io::Error::last_os_error().to_string(),
        ));
    }
    Ok(HostZone {
        bias: info.Bias,
        standard_month: info.StandardDate.wMonth,
        standard_bias: info.StandardBias,
        daylight_month: info.DaylightDate.wMonth,
        daylight_bias: info.DaylightBias,
        daylight_now: period == TIME_ZONE_ID_DAYLIGHT,
    })
}

/// The host zone's rules read through `localtime_r` (macOS).
#[cfg(target_os = "macos")]
pub(crate) fn host_zone() -> Result<HostZone, RegistryError> {
    local_time::host_zone()
}

#[cfg(not(any(windows, target_os = "macos")))]
pub(crate) fn host_zone() -> Result<HostZone, RegistryError> {
    Err(RegistryError::new(
        "gettimeofday",
        "host time zone",
        "only the Windows and macOS host zone readers exist",
    ))
}
