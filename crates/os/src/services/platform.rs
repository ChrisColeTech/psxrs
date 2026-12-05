#[cfg(windows)]
mod audio;
#[cfg(windows)]
mod audio_codec;
#[cfg(windows)]
mod audio_codec_buffers;
#[cfg(all(windows, test))]
mod audio_codec_tests;
#[cfg(windows)]
mod audio_gone;
#[cfg(windows)]
mod disk;
#[cfg(windows)]
mod local_time;
#[cfg(windows)]
mod media;
#[cfg(windows)]
mod media_reader;
#[cfg(windows)]
mod media_types;
#[cfg(windows)]
mod random;
#[cfg(windows)]
mod socket_addresses;
#[cfg(windows)]
mod socket_wait;
#[cfg(windows)]
mod sockets;
#[cfg(not(windows))]
#[path = "platform/sockets_absent.rs"]
mod sockets;

pub(crate) use sockets::{HostSocket, ready as sockets_ready};

#[cfg(windows)]
pub(crate) use local_time::offset_at as zone_offset_at;
#[cfg(windows)]
pub(crate) use random::fill as fill_random;

#[cfg(not(windows))]
pub(crate) fn zone_offset_at(_utc: i64) -> Result<i64, RegistryError> {
    let reason = "only the Windows host zone reader exists";
    Err(RegistryError::new("host time zone", "offset", reason))
}

use std::sync::Arc;

/// This machine's audio decoders for libSceAjm (Media Foundation; elsewhere `ajm::host` says
/// there are none).
#[cfg(windows)]
pub(crate) fn codec_host() -> Arc<dyn crate::ps5_hle::ajm::host::CodecHost> {
    audio_codec::host()
}

/// The bytes that can still be written under the existing host folder `folder`.
#[cfg(windows)]
pub(crate) fn free_bytes(folder: &std::path::Path) -> Result<u64, RegistryError> {
    disk::free_bytes(folder)
}

#[cfg(not(windows))]
pub(crate) fn free_bytes(folder: &std::path::Path) -> Result<u64, RegistryError> {
    let folder = folder.display().to_string();
    let reason = "only the Windows free-space query exists";
    Err(RegistryError::new("host disk", folder, reason))
}

/// This machine's movie decoders (Media Foundation).
#[cfg(windows)]
pub(crate) fn media_host() -> Arc<dyn crate::av_player::MediaHost> {
    media::host()
}

/// No movie decoder exists for this host yet: opening a movie says so.
#[cfg(not(windows))]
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

/// Whether the machine has an audio output device (`waveOutGetNumDevs`); a session without an
/// audio endpoint, such as a disconnected remote one, has none.
#[cfg(windows)]
pub(crate) fn audio_output_present() -> bool {
    // SAFETY: no arguments; the call only counts devices.
    unsafe { windows_sys::Win32::Media::Audio::waveOutGetNumDevs() > 0 }
}

/// Elsewhere the host's own `open` says whether a port can play.
#[cfg(not(windows))]
pub(crate) fn audio_output_present() -> bool {
    true
}

/// No audio sink exists for this host yet: opening a port says so.
#[cfg(not(windows))]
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

#[cfg(not(windows))]
pub(crate) fn host_zone() -> Result<HostZone, RegistryError> {
    Err(RegistryError::new(
        "gettimeofday",
        "host time zone",
        "only the Windows host zone reader exists",
    ))
}

/// The host's time-stamp counter.
pub(crate) fn read_tsc() -> u64 {
    // SAFETY: RDTSC reads a counter; it has no memory operands and x86-64 always provides it.
    unsafe { std::arch::x86_64::_rdtsc() }
}

pub(crate) fn tsc_frequency() -> Result<u64, RegistryError> {
    let maximum = std::arch::x86_64::__cpuid(0).eax;
    if maximum < 0x15 {
        return Err(RegistryError::new(
            "sceKernelGetTscFrequency",
            "CPUID.15H",
            "host does not enumerate TSC frequency",
        ));
    }
    let leaf = std::arch::x86_64::__cpuid(0x15);
    if leaf.eax == 0 || leaf.ebx == 0 || leaf.ecx == 0 {
        return Err(RegistryError::new(
            "sceKernelGetTscFrequency",
            "CPUID.15H",
            "host returned an incomplete TSC ratio",
        ));
    }
    Ok(u64::from(leaf.ecx) * u64::from(leaf.ebx) / u64::from(leaf.eax))
}
