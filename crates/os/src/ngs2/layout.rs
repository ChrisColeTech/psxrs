//! `libSceNgs2`'s numbers: error codes, rack ids, structure sizes and field offsets, waveform
//! type codes, parameter ids. reference-matched: rps5e `crates/ps5hle/src/audio/ngs2/
//! engine.rs:94-181, 262-300, 350-359, 457-500, 560-632` and `mod.rs:44-67`, `waveform.rs:24-42`
//! (which records the pan codes as measured on a PS5 and the rest as the library's own);
//! shadPS4Plus `ngs2/ngs2_error.h` for the code names.

pub(crate) const INVALID_OUT_ADDRESS: u64 = 0x804a_8010;
pub(crate) const INVALID_WAVEFORM_ADDRESS: u64 = 0x804a_8055;
pub(crate) const INVALID_SYSTEM_HANDLE: u64 = 0x804a_8201;
pub(crate) const INVALID_RACK_HANDLE: u64 = 0x804a_8202;
pub(crate) const INVALID_VOICE_HANDLE: u64 = 0x804a_8203;
pub(crate) const INVALID_VOICE_INDEX: u64 = 0x804a_8305;
pub(crate) const INVALID_VOICE_ACCESS: u64 = 0x804a_8351;
pub(crate) const NULL_PARAM_LIST: u64 = 0x804a_8360;
pub(crate) const INVALID_WAVEFORM_DATA: u64 = 0x804a_8430;
pub(crate) const UNKNOWN_WAVEFORM_FORMAT: u64 = 0x804a_8432;
/// What the library answers for an argument it rejects without a code of its own.
pub(crate) const INVALID_ARGUMENT: u64 = 0x8002_0016;

pub(crate) const RACK_SAMPLER: u32 = 0x1000;
pub(crate) const RACK_SUBMIXER: u32 = 0x2000;
pub(crate) const RACK_MASTERING: u32 = 0x3000;

/// The working memory a system asks for; its handle is that buffer's address.
pub(crate) const SYSTEM_BUFFER_BYTES: u64 = 0x400;
/// A rack's working memory: a header, then one slot per voice. A voice's handle is its
/// slot's address.
pub(crate) const RACK_HEADER_BYTES: u64 = 0x400;
pub(crate) const VOICE_STRIDE: u64 = 0x100;

/// `SceNgs2ContextBufferInfo`: the buffer at 0, its size at 8, user data at 56.
pub(crate) const BUFFER_INFO_BYTES: usize = 64;
pub(crate) const BUFFER_SIZE: usize = 8;
pub(crate) const BUFFER_USER_DATA: usize = 56;
/// `SceNgs2BufferAllocator`: the handlers that allocate and free, and the title's data.
pub(crate) const ALLOCATOR_BYTES: usize = 24;
/// `SceNgs2SystemOption` (144 bytes): grain samples at 112, sample rate at 116.
pub(crate) const SYSTEM_OPTION_BYTES: usize = 144;
pub(crate) const SYSTEM_GRAIN: usize = 112;
pub(crate) const SYSTEM_RATE: usize = 116;
pub(crate) const DEFAULT_GRAIN: u32 = 256;
pub(crate) const DEFAULT_RATE: u32 = 48_000;
/// The common head of every rack option (176 bytes): voices at 80, matrices at 88, ports at 92.
pub(crate) const RACK_OPTION_BYTES: usize = 176;
pub(crate) const RACK_VOICES: usize = 80;
pub(crate) const RACK_MATRICES: usize = 88;
pub(crate) const RACK_PORTS: usize = 92;
/// `SceNgs2RenderBufferInfo` (24 bytes): buffer, size, waveform type at 16, channels at 20.
pub(crate) const RENDER_BUFFER_BYTES: usize = 24;
pub(crate) const RENDER_BUFFERS: u64 = 64;
pub(crate) const CHANNELS: usize = 8;

pub(crate) const PCM_I16: u32 = 0x12;
pub(crate) const PCM_F32: u32 = 0x18;
/// `SceNgs2WaveformBlock`: data offset, data size, repeats at 16, skipped samples at 20,
/// samples at 24, user data at 32.
pub(crate) const BLOCK_BYTES: usize = 40;
pub(crate) const REPEAT_FOREVER: u32 = u32::MAX;
/// `SceNgs2WaveformInfo`: the format (24 bytes), then data offset and size, loop points,
/// sample count and unit sizes, a block count at 0x44 and up to four blocks from 0x48.
pub(crate) const WAVEFORM_INFO_BYTES: usize = 0x48 + 4 * BLOCK_BYTES;

/// The voices, matrices and ports a rack has when its option is null.
pub(crate) fn rack_defaults(rack: u32) -> Option<(u32, u32, u32)> {
    match rack {
        RACK_SAMPLER => Some((256, 1, 8)),
        RACK_SUBMIXER => Some((1, 1, 8)),
        RACK_MASTERING => Some((1, 0, 0)),
        _ => None,
    }
}

pub(crate) fn u32_at(bytes: &[u8], at: usize) -> u32 {
    let mut word = [0u8; 4];
    if let Some(field) = bytes.get(at..at + 4) {
        word.copy_from_slice(field);
    }
    u32::from_le_bytes(word)
}

pub(crate) fn u64_at(bytes: &[u8], at: usize) -> u64 {
    u64::from(u32_at(bytes, at)) | u64::from(u32_at(bytes, at + 4)) << 32
}

pub(crate) fn f32_at(bytes: &[u8], at: usize) -> f32 {
    f32::from_bits(u32_at(bytes, at))
}
