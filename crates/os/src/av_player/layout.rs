//! The guest structures of `libSceAvPlayer` as bytes, its result codes and event ids.
//! reference-matched: shadPS4Plus `avplayer/avplayer.h:24-250` (every layout below, the
//! stream types, the event ids), `avplayer_error.h` (codes).

pub(crate) use super::init_data::{
    Allocator, FileCalls, INIT_BYTES, InitData, POST_INIT_BYTES, init_data, unpadded_pictures,
};
use super::media::{MediaStream, StreamKind, VideoFrame};

pub(crate) const INVALID_PARAMS: u64 = 0x806a_0001;
pub(crate) const OPERATION_FAILED: u64 = 0x806a_0002;

pub(crate) const EVENT_STOP: u64 = 0x01;
pub(crate) const EVENT_READY: u64 = 0x02;
pub(crate) const EVENT_PLAY: u64 = 0x03;
pub(crate) const EVENT_PAUSE: u64 = 0x04;

pub(crate) const FRAME_INFO_BYTES: usize = 40;
pub(crate) const FRAME_INFO_EX_BYTES: usize = 104;
pub(crate) const STREAM_INFO_BYTES: usize = 40;
const DETAILS: usize = 24;
const STREAM_VIDEO: u32 = 0;
const STREAM_AUDIO: u32 = 1;
const STREAM_UNKNOWN: u32 = 3;
const MACROBLOCK: u32 = 16;

pub(crate) fn u32_at(bytes: &[u8], at: usize) -> u32 {
    let mut word = [0u8; 4];
    word.copy_from_slice(&bytes[at..at + 4]);
    u32::from_le_bytes(word)
}

pub(crate) fn u64_at(bytes: &[u8], at: usize) -> u64 {
    let mut word = [0u8; 8];
    word.copy_from_slice(&bytes[at..at + 8]);
    u64::from_le_bytes(word)
}

fn put(bytes: &mut [u8], at: usize, value: &[u8]) {
    bytes[at..at + value.len()].copy_from_slice(value);
}

/// The size of the picture as the title's texture holds it: whole macroblocks unless the
/// unpadded decoder was asked for.
pub(crate) fn texture_size(width: u32, height: u32, unpadded: bool) -> (u32, u32) {
    if unpadded {
        (width, height)
    } else {
        (
            width.next_multiple_of(MACROBLOCK),
            height.next_multiple_of(MACROBLOCK),
        )
    }
}

/// `SceAvPlayerStreamInfo`. Durations are milliseconds; an audio stream's size is 0.
pub(crate) fn stream_info(stream: &MediaStream, unpadded: bool) -> [u8; STREAM_INFO_BYTES] {
    let mut info = [0u8; STREAM_INFO_BYTES];
    let details = 8;
    let kind = match stream.kind {
        StreamKind::Video => {
            let (width, height) = texture_size(stream.width, stream.height, unpadded);
            let aspect = stream.width as f32 / stream.height.max(1) as f32;
            put(&mut info, details, &width.to_le_bytes());
            put(&mut info, details + 4, &height.to_le_bytes());
            put(&mut info, details + 8, &aspect.to_le_bytes());
            STREAM_VIDEO
        }
        StreamKind::Audio => {
            put(&mut info, details, &stream.channels.to_le_bytes());
            put(&mut info, details + 4, &stream.sample_rate.to_le_bytes());
            STREAM_AUDIO
        }
        StreamKind::Other => STREAM_UNKNOWN,
    };
    put(&mut info, 0, &kind.to_le_bytes());
    if stream.kind != StreamKind::Other {
        put(&mut info, details + 12, &stream.language);
    }
    put(&mut info, 24, &stream.duration_ms.to_le_bytes());
    info
}

/// `SceAvPlayerFrameInfoEx` for a picture written at `data`; the first `FRAME_INFO_BYTES`
/// with the short details are `SceAvPlayerFrameInfo`.
pub(crate) fn video_info(
    data: u64,
    frame: &VideoFrame,
    stream: &MediaStream,
    unpadded: bool,
) -> [u8; FRAME_INFO_EX_BYTES] {
    let (width, height) = texture_size(frame.width, frame.height, unpadded);
    let mut info = [0u8; FRAME_INFO_EX_BYTES];
    put(&mut info, 0, &data.to_le_bytes());
    put(&mut info, 16, &(frame.timestamp_us / 1000).to_le_bytes());
    put(&mut info, DETAILS, &width.to_le_bytes());
    put(&mut info, DETAILS + 4, &height.to_le_bytes());
    put(&mut info, DETAILS + 8, &stream.pixel_aspect.to_le_bytes());
    put(&mut info, DETAILS + 12, &stream.language);
    put(&mut info, DETAILS + 16, &stream.frame_rate.to_le_bytes());
    put(
        &mut info,
        DETAILS + 24,
        &(width - frame.width).to_le_bytes(),
    );
    put(
        &mut info,
        DETAILS + 32,
        &(height - frame.height).to_le_bytes(),
    );
    put(&mut info, DETAILS + 36, &width.to_le_bytes());
    info[DETAILS + 40] = 8;
    info[DETAILS + 41] = 8;
    info[DETAILS + 42] = u8::from(frame.full_range);
    info
}

/// `SceAvPlayerFrameInfo` for `bytes` of PCM written at `data`.
pub(crate) fn audio_info(
    data: u64,
    timestamp_ms: u64,
    stream: &MediaStream,
    bytes: u32,
) -> [u8; FRAME_INFO_BYTES] {
    let mut info = [0u8; FRAME_INFO_BYTES];
    put(&mut info, 0, &data.to_le_bytes());
    put(&mut info, 16, &timestamp_ms.to_le_bytes());
    put(&mut info, DETAILS, &stream.channels.to_le_bytes());
    put(&mut info, DETAILS + 4, &stream.sample_rate.to_le_bytes());
    put(&mut info, DETAILS + 8, &bytes.to_le_bytes());
    put(&mut info, DETAILS + 12, &stream.language);
    info
}
