//! CoreAudio/AudioToolbox FFI: the C types, `reference-matched` constants, and entry points
//! the sink and the device query call. Values are read from the macOS SDK headers
//! (AudioQueue.h, CoreAudioBaseTypes.h, AudioHardwareBase.h).

use std::ffi::{c_int, c_void};

use crate::RegistryError;

/// `kAudioQueueErr_InvalidDevice` (AudioQueue.h): no queue could be made on any output device.
pub(crate) const INVALID_DEVICE: c_int = -66_680;

/// `kAudioFormatFlagIsPacked | kAudioFormatFlagIsSignedInteger` (16-bit little-endian PCM).
const PCM_FLAGS: u32 = 0x8 | 0x4;

pub(crate) type OsStatus = c_int;
pub(crate) type AudioQueueRef = *mut c_void;
pub(crate) type AudioQueueBufferRef = *mut AudioQueueBuffer;
/// `AudioQueueOutputCallback`: `(void *userData, AudioQueueRef, AudioQueueBufferRef)`.
pub(crate) type OutputCallback =
    unsafe extern "C" fn(*mut c_void, AudioQueueRef, AudioQueueBufferRef);

/// `AudioStreamBasicDescription` (CoreAudioBaseTypes.h), what an output queue is opened on.
#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct StreamFormat {
    pub sample_rate: f64,
    pub format_id: u32,
    pub format_flags: u32,
    pub bytes_per_packet: u32,
    pub frames_per_packet: u32,
    pub bytes_per_frame: u32,
    pub channels_per_frame: u32,
    pub bits_per_channel: u32,
    pub reserved: u32,
}

/// `AudioQueueBuffer` (AudioQueue.h); only the data fields are written here.
#[repr(C)]
pub(crate) struct AudioQueueBuffer {
    pub data_bytes_capacity: u32,
    pub data: *mut c_void,
    pub data_byte_size: u32,
    pub user_data: *mut c_void,
    pub packet_description_capacity: u32,
    pub packet_descriptions: *mut c_void,
    pub packet_description_count: u32,
}

/// `AudioObjectPropertyAddress` (AudioHardwareBase.h): selector, scope, element.
#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct PropertyAddress {
    selector: u32,
    scope: u32,
    element: u32,
}

pub(crate) fn failed(call: &'static str, code: OsStatus) -> RegistryError {
    RegistryError::new("host audio", call, format!("OSStatus {code}"))
}

/// The 16-bit interleaved PCM format `open` asks the default output device for.
pub(crate) fn pcm_format(sample_rate: u32, channels: u16) -> StreamFormat {
    let frame_bytes = channels as u32 * 2;
    StreamFormat {
        sample_rate: f64::from(sample_rate),
        format_id: u32::from_be_bytes(*b"lpcm"),
        format_flags: PCM_FLAGS,
        bytes_per_packet: frame_bytes,
        frames_per_packet: 1,
        bytes_per_frame: frame_bytes,
        channels_per_frame: u32::from(channels),
        bits_per_channel: 16,
        reserved: 0,
    }
}

unsafe extern "C" {
    pub(crate) fn AudioQueueNewOutput(
        format: *const StreamFormat,
        callback: Option<OutputCallback>,
        user_data: *mut c_void,
        run_loop: *mut c_void,
        run_loop_mode: *mut c_void,
        flags: u32,
        queue: *mut AudioQueueRef,
    ) -> OsStatus;
    pub(crate) fn AudioQueueAllocateBuffer(
        queue: AudioQueueRef,
        byte_size: u32,
        buffer: *mut AudioQueueBufferRef,
    ) -> OsStatus;
    pub(crate) fn AudioQueueEnqueueBuffer(
        queue: AudioQueueRef,
        buffer: AudioQueueBufferRef,
        packet_descs: u32,
        descs: *const c_void,
    ) -> OsStatus;
    pub(crate) fn AudioQueueStart(queue: AudioQueueRef, start_time: *const c_void) -> OsStatus;
    pub(crate) fn AudioQueueStop(queue: AudioQueueRef, immediate: u8) -> OsStatus;
    pub(crate) fn AudioQueueDispose(queue: AudioQueueRef, immediate: u8) -> OsStatus;
    fn AudioObjectGetPropertyData(
        object: u32,
        address: *const PropertyAddress,
        qualifier_size: u32,
        qualifier: *const c_void,
        data_size: *mut u32,
        data: *mut c_void,
    ) -> OsStatus;
}

/// Whether the machine has a default output device (CoreAudio `AudioObjectGetPropertyData` for
/// `kAudioHardwarePropertyDefaultOutputDevice`); a session without one has none.
pub(crate) fn audio_output_present() -> bool {
    const SYSTEM_OBJECT: u32 = 1;
    const DEFAULT_OUTPUT: u32 = u32::from_be_bytes(*b"dOut");
    const GLOBAL: u32 = u32::from_be_bytes(*b"glob");
    let address = PropertyAddress {
        selector: DEFAULT_OUTPUT,
        scope: GLOBAL,
        element: 0,
    };
    let mut device: u32 = 0;
    let mut size = size_of::<u32>() as u32;
    // SAFETY: `address` and `device` are valid for the call on the system object; the result is
    // checked, and `device` stays `kAudioObjectUnknown` (0) when there is no device.
    let code = unsafe {
        AudioObjectGetPropertyData(
            SYSTEM_OBJECT,
            &address,
            0,
            std::ptr::null(),
            &mut size,
            (&mut device as *mut u32).cast(),
        )
    };
    code == 0 && device != 0
}
