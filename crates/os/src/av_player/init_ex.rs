//! `sceAvPlayerInitEx(const SceAvPlayerInitDataEx *, handle *)` and
//! `sceAvPlayerJumpToTime(handle, u64 milliseconds)`.
//!
//! InitEx makes a player as `sceAvPlayerInit` does, from the extended data: its size word,
//! then the same allocator, file and event words (at 8), and the frame-buffer count and
//! auto-start where the size says (the PS5's 0x230 bytes: at 0x228 and 0x74; the PS4's
//! smaller form: at 164 and 168). Null pointers or a missing allocator function are
//! INVALID_PARAMS; the handle is written on success.
//!
//! JumpToTime checks the player (INVALID_PARAMS) and that it has a ready movie
//! (OPERATION_FAILED otherwise); a jump then stops by name: the host's movie decoder does not
//! seek yet.
//!
//! reference-matched: AnyPS5 `libSceAvPlayer/Export.cpp:35-37,228-266` (the PS5 sizes and
//! offsets, the checks), `src/Player.cpp:360-365` (a jump needs a source in Ready, Play or
//! Pause); shadPS4Plus `avplayer/avplayer.h:212-234` (the PS4 form), `avplayer.cpp:119-143`.

use super::layout::{INIT_BYTES, INVALID_PARAMS, OPERATION_FAILED, init_data};
use super::player::State;
use super::{Shared, argument};
use crate::{Args, RegistryError};

const PS5_BYTES: u64 = 0x230;
const PS5_FRAME_BUFFERS: usize = 0x228;
const PS5_AUTO_START: usize = 0x74;
const PS4_FRAME_BUFFERS: usize = 164;
const PS4_AUTO_START: usize = 168;
/// The allocator, file and event words: twelve, after the size word.
const WORDS: std::ops::Range<usize> = 8..104;
/// Where `init_data` reads the frame-buffer count and auto-start.
const FRAME_BUFFERS: usize = 104;
const AUTO_START: usize = 108;

pub(crate) fn init_ex(shared: &Shared, args: &dyn Args) -> Result<u64, RegistryError> {
    let (data, output) = (argument(args, 0), argument(args, 1));
    if data == 0 || output == 0 {
        return Ok(INVALID_PARAMS);
    }
    let mut size = [0u8; 8];
    args.read_memory(data, &mut size)?;
    let (frames, start) = match u64::from_le_bytes(size) >= PS5_BYTES {
        true => (PS5_FRAME_BUFFERS, PS5_AUTO_START),
        false => (PS4_FRAME_BUFFERS, PS4_AUTO_START),
    };
    let mut extended = vec![0u8; (frames + 4).max(start + 1)];
    args.read_memory(data, &mut extended)?;
    let mut bytes = [0u8; INIT_BYTES];
    bytes[..WORDS.len()].copy_from_slice(&extended[WORDS]);
    bytes[FRAME_BUFFERS..FRAME_BUFFERS + 4].copy_from_slice(&extended[frames..frames + 4]);
    bytes[AUTO_START] = extended[start];
    let init = init_data(&bytes);
    let allocator = &init.allocator;
    let functions = [
        allocator.allocate,
        allocator.deallocate,
        allocator.allocate_texture,
        allocator.deallocate_texture,
    ];
    if functions.contains(&0) {
        return Ok(INVALID_PARAMS);
    }
    let handle = shared.players()?.create(init);
    args.write_memory(output, &handle.to_le_bytes())?;
    Ok(0)
}

pub(crate) fn jump_to_time(shared: &Shared, args: &dyn Args) -> Result<u64, RegistryError> {
    let (handle, milliseconds) = (argument(args, 0), argument(args, 1));
    let mut players = shared.players()?;
    let Some(player) = players.get(handle) else {
        return Ok(INVALID_PARAMS);
    };
    let ready = matches!(player.state, State::Ready | State::Playing | State::Paused);
    if player.movie.is_none() || !ready {
        return Ok(OPERATION_FAILED);
    }
    let detail = format!("a jump to {milliseconds} ms: the host's movie decoder does not seek");
    Err(RegistryError::new(
        "Unimplemented",
        "sceAvPlayerJumpToTime",
        detail,
    ))
}
