//! `sceAvPlayerGetVideoData`, `GetVideoDataEx` and `GetAudioData`: the next picture or PCM
//! block of a playing movie, written into one of the title's buffers, when its time has come.
//! reference-matched: shadPS4Plus `avplayer/avplayer_source.cpp:313-362` (false unless
//! playing; a picture is held until the audio handed out has reached its time, or, without
//! audio, until the playback clock has; audio is never held), `:545-615` (the padded NV12
//! layout: luma rows at the padded width, chroma from padded width x padded height), `:705-736`
//! (PCM blocks of at most 1,024 frames, their size in bytes). Timestamps are milliseconds.

use super::guest_copy::copy_in;
use super::layout::{FRAME_INFO_BYTES, audio_info, texture_size, video_info};
use super::media::VideoFrame;
use super::movie::Movie;
use super::playback::AUDIO_FRAMES;
use super::player::{Player, State};
use super::{LIBRARY, Shared, argument};
use crate::{Args, RegistryError};

/// Decodes ahead by one picture and one PCM block, so the movie's end is known as soon as
/// its last data is handed out; at the end a looping movie starts over.
fn fill(player: &mut Player, now_ms: u64) -> Result<(), RegistryError> {
    let looping = player.looping;
    let Some(movie) = player.movie.as_mut() else {
        return Ok(());
    };
    for pass in 0..2 {
        if let (Some(stream), None, false) = (movie.video, &movie.picture, movie.video_ended) {
            movie.picture = movie.next_picture(stream)?;
            movie.video_ended = movie.picture.is_none();
        }
        if let (Some(stream), true, false) = (movie.audio, movie.pcm.is_empty(), movie.audio_ended)
        {
            match movie.next_pcm(stream)? {
                Some((time, samples)) => {
                    movie.pcm_time_us = time;
                    movie.pcm.extend(samples);
                }
                None => movie.audio_ended = true,
            }
        }
        if !movie.finished() {
            return Ok(());
        }
        if !looping || pass == 1 {
            player.state = State::Ended;
            return Ok(());
        }
        movie.restart(now_ms, true)?;
    }
    Ok(())
}

/// Whether the waiting picture's time has come.
fn due(movie: &Movie, frame: &VideoFrame, now_ms: u64) -> bool {
    let time = frame.timestamp_us / 1000;
    if movie.audio.is_some() && !movie.audio_ended {
        return time <= movie.heard_us.unwrap_or(0) / 1000;
    }
    let played = movie.played_ms(now_ms);
    played == 0 || played >= time
}

/// The picture as the title's texture holds it: rows at the padded width, the chroma after
/// the padded height.
fn padded(frame: &VideoFrame, width: usize, height: usize) -> Vec<u8> {
    let (shown, rows) = (frame.width as usize, frame.height as usize);
    let chroma_width = shown + (shown & 1);
    let mut texture = vec![0u8; width * height * 3 / 2];
    for row in 0..rows {
        let from = &frame.nv12[row * shown..(row + 1) * shown];
        texture[row * width..row * width + shown].copy_from_slice(from);
    }
    let (source, target) = (shown * rows, width * height);
    for row in 0..rows.div_ceil(2) {
        let from = &frame.nv12[source + row * chroma_width..source + (row + 1) * chroma_width];
        let at = target + row * width;
        texture[at..at + chroma_width].copy_from_slice(from);
    }
    texture
}

fn picture(shared: &Shared, args: &dyn Args, bytes: usize) -> Result<u64, RegistryError> {
    let out = argument(args, 1);
    let now = shared.now_ms();
    let mut players = shared.players()?;
    let Some(player) = players.get(argument(args, 0)).filter(|_| out != 0) else {
        return Ok(0);
    };
    if player.state != State::Playing {
        return Ok(0);
    }
    fill(player, now)?;
    let unpadded = player.unpadded;
    let Some(movie) = player.movie.as_mut() else {
        return Ok(0);
    };
    let (Some(stream), Some(frame)) = (movie.video, movie.picture.take()) else {
        return Ok(0);
    };
    if !due(movie, &frame, now) {
        movie.picture = Some(frame);
        return Ok(0);
    }
    let address = movie
        .textures
        .take()
        .ok_or_else(|| RegistryError::new(LIBRARY, "picture", "no picture buffer"))?;
    let (width, height) = texture_size(frame.width, frame.height, unpadded);
    copy_in(
        args,
        address,
        &padded(&frame, width as usize, height as usize),
    )?;
    let info = video_info(address, &frame, &movie.decoder.streams()[stream], unpadded);
    args.write_memory(out, &info[..bytes])?;
    fill(player, now)?;
    Ok(1)
}

pub(crate) fn video(shared: &Shared, args: &dyn Args) -> Result<u64, RegistryError> {
    picture(shared, args, FRAME_INFO_BYTES)
}

pub(crate) fn video_ex(shared: &Shared, args: &dyn Args) -> Result<u64, RegistryError> {
    picture(shared, args, super::layout::FRAME_INFO_EX_BYTES)
}

pub(crate) fn audio(shared: &Shared, args: &dyn Args) -> Result<u64, RegistryError> {
    let out = argument(args, 1);
    let now = shared.now_ms();
    let mut players = shared.players()?;
    let Some(player) = players.get(argument(args, 0)).filter(|_| out != 0) else {
        return Ok(0);
    };
    if player.state != State::Playing {
        return Ok(0);
    }
    fill(player, now)?;
    let Some(movie) = player.movie.as_mut() else {
        return Ok(0);
    };
    let Some(stream) = movie.audio.filter(|_| !movie.pcm.is_empty()) else {
        return Ok(0);
    };
    let stream = movie.decoder.streams()[stream];
    let channels = usize::from(stream.channels).max(1);
    let frames = (movie.pcm.len() / channels).min(AUDIO_FRAMES);
    let block: Vec<u8> = movie
        .pcm
        .drain(..frames * channels)
        .flat_map(i16::to_le_bytes)
        .collect();
    let address = movie
        .sounds
        .take()
        .ok_or_else(|| RegistryError::new(LIBRARY, "audio", "no audio buffer"))?;
    copy_in(args, address, &block)?;
    let time = movie.pcm_time_us;
    movie.heard_us = Some(time);
    movie.pcm_time_us += frames as u64 * 1_000_000 / u64::from(stream.sample_rate.max(1));
    let info = audio_info(address, time / 1000, &stream, block.len() as u32);
    args.write_memory(out, &info)?;
    fill(player, now)?;
    Ok(1)
}
