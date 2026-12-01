//! A player's life and its source: `sceAvPlayerInit`, `PostInit`, `AddSource`,
//! `StreamCount`, `GetStreamInfo`, `EnableStream`, `SetLooping`, `IsActive`, `Close`.
//! reference-matched: shadPS4Plus `avplayer/avplayer.cpp` (null checks and their codes, a
//! null handle from `Init` without all four allocators), `avplayer_state.cpp:13-70, 122-145`
//! (one source per player; without an event handler, or with `auto_start`, the player
//! enables the first video and audio stream and starts by itself once the source is ready).
//! A handle no `Init` returned answers `INVALID_PARAMS` (the reference dereferences it).

use super::callbacks::{event, read_mounted, read_through, release};
use super::layout::{
    EVENT_READY, INIT_BYTES, INVALID_PARAMS, OPERATION_FAILED, POST_INIT_BYTES, init_data,
    unpadded_pictures,
};
use super::media::OpenError;
use super::movie::Movie;
use super::player::State;
use super::{LIBRARY, Shared, argument, container, playback};
use crate::startup_files::read_path;
use crate::{Args, RegistryError};

const ADD_SOURCE: &str = "sceAvPlayerAddSource";

pub(crate) fn init(shared: &Shared, args: &dyn Args) -> Result<u64, RegistryError> {
    let data = argument(args, 0);
    if data == 0 {
        return Ok(0);
    }
    let mut bytes = [0u8; INIT_BYTES];
    args.read_memory(data, &mut bytes)?;
    let init = init_data(&bytes);
    let allocator = &init.allocator;
    let functions = [
        allocator.allocate,
        allocator.deallocate,
        allocator.allocate_texture,
        allocator.deallocate_texture,
    ];
    if functions.contains(&0) {
        return Ok(0);
    }
    Ok(shared.players()?.create(init))
}

pub(crate) fn post_init(shared: &Shared, args: &dyn Args) -> Result<u64, RegistryError> {
    let (handle, data) = (argument(args, 0), argument(args, 1));
    let mut players = shared.players()?;
    let Some(player) = players.get(handle).filter(|_| data != 0) else {
        return Ok(INVALID_PARAMS);
    };
    let mut bytes = [0u8; POST_INIT_BYTES];
    args.read_memory(data, &mut bytes)?;
    player.unpadded = unpadded_pictures(&bytes);
    Ok(0)
}

/// The movie's bytes, or the refusal that names the file and what it is.
fn refused(path: &str, bytes: &[u8], host: &str) -> RegistryError {
    let detail = format!(
        "{path} is {}, which the host's decoder does not read ({host})",
        container::name(bytes)
    );
    RegistryError::new(LIBRARY, ADD_SOURCE, detail)
}

pub(crate) fn add_source(shared: &Shared, args: &dyn Args) -> Result<u64, RegistryError> {
    let (handle, name) = (argument(args, 0), argument(args, 1));
    let init = match shared.players()?.get(handle) {
        None => return Ok(INVALID_PARAMS),
        Some(_) if name == 0 => return Ok(INVALID_PARAMS),
        Some(player) if player.movie.is_some() => return Ok(OPERATION_FAILED),
        Some(player) => player.init,
    };
    let path = read_path(args, name, ADD_SOURCE)?;
    if path.is_empty() {
        return Ok(OPERATION_FAILED);
    }
    let read = match &init.files {
        Some(files) => read_through(args, &init.allocator, files, name),
        None => read_mounted(&shared.vfs, &path),
    };
    let opened = read.and_then(|bytes| match bytes {
        None => Ok(None),
        Some(bytes) => {
            let head = bytes[..bytes.len().min(256)].to_vec();
            let edits = super::edit_list::tracks(&bytes);
            match shared.host.open(bytes) {
                Err(OpenError::Unsupported(host)) => {
                    Err(OpenError::Host(refused(&path, &head, &host)))
                }
                other => other.map(|decoder| Some((decoder, edits))),
            }
        }
    });
    let (decoder, tracks) = match opened {
        Ok(Some(opened)) => opened,
        Ok(None) => return Ok(OPERATION_FAILED),
        Err(OpenError::Host(error)) => return Err(error),
        Err(OpenError::Unsupported(host)) => return Err(refused(&path, &[], &host)),
    };
    let starts_itself = init.event_callback == 0 || init.auto_start;
    match shared.players()?.get(handle) {
        Some(player) if player.movie.is_none() => {
            let mut movie = Movie::new(decoder, &tracks);
            if starts_itself {
                movie.enable_first()?;
            }
            player.movie = Some(movie);
            player.state = State::Ready;
        }
        _ => return Ok(OPERATION_FAILED),
    }
    if starts_itself {
        return playback::start_player(shared, args, handle).map(|_| 0);
    }
    event(args, &init, EVENT_READY)?;
    Ok(0)
}

pub(crate) fn stream_count(shared: &Shared, args: &dyn Args) -> Result<u64, RegistryError> {
    let mut players = shared.players()?;
    let Some(player) = players.get(argument(args, 0)) else {
        return Ok(INVALID_PARAMS);
    };
    Ok(match &player.movie {
        Some(movie) => movie.stream_count() as u64,
        None => OPERATION_FAILED,
    })
}

pub(crate) fn stream_info(shared: &Shared, args: &dyn Args) -> Result<u64, RegistryError> {
    let (index, out) = (argument(args, 1) as u32 as usize, argument(args, 2));
    let mut players = shared.players()?;
    let Some(player) = players.get(argument(args, 0)).filter(|_| out != 0) else {
        return Ok(INVALID_PARAMS);
    };
    let stream = player.movie.as_ref().and_then(|movie| {
        let stream = movie.stream(index)?;
        Some(super::layout::stream_info(stream, player.unpadded))
    });
    match stream {
        Some(info) => args.write_memory(out, &info).map(|()| 0),
        None => Ok(OPERATION_FAILED),
    }
}

pub(crate) fn enable(shared: &Shared, args: &dyn Args) -> Result<u64, RegistryError> {
    let mut players = shared.players()?;
    let Some(player) = players.get(argument(args, 0)) else {
        return Ok(INVALID_PARAMS);
    };
    let enabled = match &mut player.movie {
        Some(movie) => movie.enable(argument(args, 1) as u32 as usize)?,
        None => false,
    };
    Ok(if enabled { 0 } else { OPERATION_FAILED })
}

pub(crate) fn set_looping(shared: &Shared, args: &dyn Args) -> Result<u64, RegistryError> {
    let mut players = shared.players()?;
    let Some(player) = players.get(argument(args, 0)) else {
        return Ok(INVALID_PARAMS);
    };
    if player.movie.is_none() {
        return Ok(OPERATION_FAILED);
    }
    player.looping = argument(args, 1) & 0xff != 0;
    Ok(0)
}

pub(crate) fn is_active(shared: &Shared, args: &dyn Args) -> Result<u64, RegistryError> {
    let mut players = shared.players()?;
    let active = players.get(argument(args, 0)).is_some_and(|p| p.active());
    Ok(u64::from(active))
}

pub(crate) fn close(shared: &Shared, args: &dyn Args) -> Result<u64, RegistryError> {
    let Some(player) = shared.players()?.remove(argument(args, 0)) else {
        return Ok(INVALID_PARAMS);
    };
    if let Some(movie) = player.movie {
        for (ring, texture) in [(movie.textures, true), (movie.sounds, false)] {
            for address in ring.addresses {
                release(args, &player.init.allocator, texture, address)?;
            }
        }
    }
    Ok(0)
}
