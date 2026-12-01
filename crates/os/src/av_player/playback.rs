//! `sceAvPlayerStart`, `Stop`, `Pause`, `Resume`: the buffers a playing movie hands out are
//! allocated at the start and given back at the stop, and each change is told to the title.
//! reference-matched: shadPS4Plus `avplayer/avplayer_state.cpp:147-200, 232-248` (which
//! states each call accepts; a start while playing stops first; pausing an ended movie
//! succeeds without an event), `avplayer_source.cpp:33-37, 196-262` (2 to 16 picture buffers
//! of the padded picture, eight audio buffers of 1,024 frames, all aligned to 0x100).

use super::callbacks::{allocate, event, release};
use super::layout::{
    Allocator, EVENT_PAUSE, EVENT_PLAY, EVENT_STOP, INVALID_PARAMS, InitData, OPERATION_FAILED,
    texture_size,
};
use super::player::{Ring, State};
use super::{Shared, argument};
use crate::{Args, RegistryError};

const PICTURE_BUFFERS: std::ops::RangeInclusive<i32> = 2..=16;
const AUDIO_BUFFERS: usize = 8;
/// Frames of PCM one `sceAvPlayerGetAudioData` hands out at most.
pub(crate) const AUDIO_FRAMES: usize = 1024;

/// What a start must allocate: the picture buffers and the audio buffers, count and bytes.
struct Plan {
    init: InitData,
    playing: bool,
    pictures: (usize, u64),
    sounds: (usize, u64),
}

fn plan(shared: &Shared, handle: u64) -> Result<Result<Plan, u64>, RegistryError> {
    let mut players = shared.players()?;
    let Some(player) = players.get(handle) else {
        return Ok(Err(INVALID_PARAMS));
    };
    let Some(movie) = &player.movie else {
        return Ok(Err(OPERATION_FAILED));
    };
    if movie.video.is_none() && movie.audio.is_none() {
        return Ok(Err(OPERATION_FAILED));
    }
    let streams = movie.decoder.streams();
    let pictures = movie.video.map_or((0, 0), |stream| {
        let stream = &streams[stream];
        let (width, height) = texture_size(stream.width, stream.height, player.unpadded);
        let count = player
            .init
            .frame_buffers
            .clamp(*PICTURE_BUFFERS.start(), *PICTURE_BUFFERS.end());
        (count as usize, u64::from(width) * u64::from(height) * 3 / 2)
    });
    let sounds = movie.audio.map_or((0, 0), |stream| {
        let bytes = usize::from(streams[stream].channels) * 2 * AUDIO_FRAMES;
        (AUDIO_BUFFERS, bytes as u64)
    });
    Ok(Ok(Plan {
        init: player.init,
        playing: matches!(player.state, State::Playing | State::Paused | State::Ended),
        pictures,
        sounds,
    }))
}

fn buffers(
    args: &dyn Args,
    allocator: &Allocator,
    texture: bool,
    (count, bytes): (usize, u64),
) -> Result<Vec<u64>, RegistryError> {
    (0..count)
        .map(|_| allocate(args, allocator, texture, bytes))
        .collect()
}

/// Starts `handle`'s movie from its beginning; the code when it cannot.
pub(crate) fn start_player(
    shared: &Shared,
    args: &dyn Args,
    handle: u64,
) -> Result<u64, RegistryError> {
    let plan = match plan(shared, handle)? {
        Ok(plan) => plan,
        Err(code) => return Ok(code),
    };
    if plan.playing {
        stop_player(shared, args, handle)?;
    }
    let allocator = &plan.init.allocator;
    let pictures = buffers(args, allocator, true, plan.pictures)?;
    let sounds = buffers(args, allocator, false, plan.sounds)?;
    let now = shared.now_ms();
    {
        let mut players = shared.players()?;
        let player = players.get(handle);
        let Some((player, movie)) =
            player.and_then(|p| p.movie.as_mut().map(|m| (&mut p.state, m)))
        else {
            return Ok(OPERATION_FAILED);
        };
        movie.textures = Ring::new(pictures);
        movie.sounds = Ring::new(sounds);
        movie.restart(now, *player == State::Stopped)?;
        *player = State::Playing;
    }
    event(args, &plan.init, EVENT_PLAY)?;
    Ok(0)
}

/// Stops `handle`'s movie and gives its buffers back; the code when nothing was playing.
pub(crate) fn stop_player(
    shared: &Shared,
    args: &dyn Args,
    handle: u64,
) -> Result<u64, RegistryError> {
    let (init, pictures, sounds) = {
        let mut players = shared.players()?;
        let Some(player) = players.get(handle) else {
            return Ok(INVALID_PARAMS);
        };
        let playing = matches!(player.state, State::Playing | State::Paused | State::Ended);
        let Some(movie) = player.movie.as_mut().filter(|_| playing) else {
            return Ok(OPERATION_FAILED);
        };
        player.state = State::Stopped;
        let pictures = std::mem::take(&mut movie.textures).addresses;
        (
            player.init,
            pictures,
            std::mem::take(&mut movie.sounds).addresses,
        )
    };
    for (addresses, texture) in [(pictures, true), (sounds, false)] {
        for address in addresses {
            release(args, &init.allocator, texture, address)?;
        }
    }
    event(args, &init, EVENT_STOP)?;
    Ok(0)
}

pub(crate) fn start(shared: &Shared, args: &dyn Args) -> Result<u64, RegistryError> {
    start_player(shared, args, argument(args, 0))
}

pub(crate) fn stop(shared: &Shared, args: &dyn Args) -> Result<u64, RegistryError> {
    stop_player(shared, args, argument(args, 0))
}

pub(crate) fn pause(shared: &Shared, args: &dyn Args) -> Result<u64, RegistryError> {
    let now = shared.now_ms();
    let init = {
        let mut players = shared.players()?;
        let Some(player) = players.get(argument(args, 0)) else {
            return Ok(INVALID_PARAMS);
        };
        match (player.state, player.movie.as_mut()) {
            (State::Ended, Some(_)) => return Ok(0),
            (State::Playing, Some(movie)) => movie.paused_ms = Some(now),
            _ => return Ok(OPERATION_FAILED),
        }
        player.state = State::Paused;
        player.init
    };
    event(args, &init, EVENT_PAUSE)?;
    Ok(0)
}

pub(crate) fn resume(shared: &Shared, args: &dyn Args) -> Result<u64, RegistryError> {
    let now = shared.now_ms();
    let init = {
        let mut players = shared.players()?;
        let Some(player) = players.get(argument(args, 0)) else {
            return Ok(INVALID_PARAMS);
        };
        match (player.state, player.movie.as_mut()) {
            (State::Paused, Some(movie)) => {
                let paused = movie.paused_ms.take().unwrap_or(now);
                movie.started_ms += now.saturating_sub(paused);
            }
            _ => return Ok(OPERATION_FAILED),
        }
        player.state = State::Playing;
        player.init
    };
    event(args, &init, EVENT_PLAY)?;
    Ok(0)
}
