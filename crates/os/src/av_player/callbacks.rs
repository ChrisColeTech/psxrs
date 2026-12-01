//! Calls back into the title: its allocators (every buffer the player hands out is the
//! title's memory), its file reader, and its event handler. Never made while the players'
//! lock is held: a handler calls the library back.
//! reference-matched: shadPS4Plus `avplayer/avplayer_impl.cpp:11-70` (argument orders),
//! `avplayer_state.cpp:89-97` (the event call: object, event, source 0, data).

use super::layout::{Allocator, FileCalls, InitData};
use super::media::OpenError;
use crate::{Args, GuestCall, RegistryError};

const LIBRARY: &str = "libSceAvPlayer";
/// The alignment asked of every buffer.
pub(crate) const BUFFER_ALIGNMENT: u64 = 0x100;
/// How much of a file one call to the title's reader asks for.
const READ_BYTES: u64 = 1 << 20;
/// A movie is decoded from memory: larger files are refused by name.
const MOVIE_LIMIT: u64 = 2 << 30;

fn function(args: &dyn Args, entry: u64, arguments: [u64; 4]) -> Result<u64, RegistryError> {
    let call = GuestCall::Function { entry, arguments };
    args.guest_call(call).map(|result| result.value)
}

/// `size` bytes from the title's allocator (its texture allocator for pictures).
pub(crate) fn allocate(
    args: &dyn Args,
    allocator: &Allocator,
    texture: bool,
    size: u64,
) -> Result<u64, RegistryError> {
    let entry = if texture {
        allocator.allocate_texture
    } else {
        allocator.allocate
    };
    match function(args, entry, [allocator.object, BUFFER_ALIGNMENT, size, 0])? {
        0 => Err(RegistryError::new(
            LIBRARY,
            "allocate",
            format!("the title's allocator returned null for {size} bytes"),
        )),
        address => Ok(address),
    }
}

pub(crate) fn release(
    args: &dyn Args,
    allocator: &Allocator,
    texture: bool,
    address: u64,
) -> Result<(), RegistryError> {
    let entry = if texture {
        allocator.deallocate_texture
    } else {
        allocator.deallocate
    };
    function(args, entry, [allocator.object, address, 0, 0]).map(|_| ())
}

/// Tells the title of a state change, when it asked to be told.
pub(crate) fn event(args: &dyn Args, init: &InitData, event: u64) -> Result<(), RegistryError> {
    if init.event_callback == 0 {
        return Ok(());
    }
    function(args, init.event_callback, [init.event_object, event, 0, 0]).map(|_| ())
}

fn too_large(size: u64) -> OpenError {
    let detail = format!("a movie of {size} bytes (the limit is {MOVIE_LIMIT})");
    OpenError::Host(RegistryError::new(LIBRARY, "sceAvPlayerAddSource", detail))
}

/// The whole file named by the string at `name`, through the title's reader; None when its
/// open call fails.
pub(crate) fn read_through(
    args: &dyn Args,
    allocator: &Allocator,
    files: &FileCalls,
    name: u64,
) -> Result<Option<Vec<u8>>, OpenError> {
    let call = |entry: u64, arguments: [u64; 4]| function(args, entry, arguments);
    let host = OpenError::Host;
    if (call(files.open, [files.object, name, 0, 0]).map_err(host)? as u32).cast_signed() < 0 {
        return Ok(None);
    }
    let size = call(files.size, [files.object, 0, 0, 0]).map_err(host)?;
    if size > MOVIE_LIMIT {
        return Err(too_large(size));
    }
    let scratch = allocate(args, allocator, false, READ_BYTES).map_err(host)?;
    let mut bytes = vec![0u8; size as usize];
    let mut at = 0u64;
    let mut result = Ok(());
    while at < size && result.is_ok() {
        let wanted = READ_BYTES.min(size - at);
        result = call(files.read_offset, [files.object, scratch, at, wanted]).and_then(|got| {
            let got = u64::from((got as u32).cast_signed().max(0).cast_unsigned());
            if got == 0 || got > wanted {
                let detail = format!("the title's reader gave {got} of {wanted} bytes at {at}");
                return Err(RegistryError::new(LIBRARY, "read file", detail));
            }
            let range = at as usize..(at + got) as usize;
            at += got;
            super::guest_copy::copy_out(args, scratch, &mut bytes[range])
        });
    }
    release(args, allocator, false, scratch).map_err(host)?;
    call(files.close, [files.object, 0, 0, 0]).map_err(host)?;
    result.map(|()| Some(bytes)).map_err(host)
}

/// The whole file at the guest path `path`, from the mounts; None when no file is there.
pub(crate) fn read_mounted(vfs: &crate::Vfs, path: &str) -> Result<Option<Vec<u8>>, OpenError> {
    let failed = |detail: String| OpenError::Host(RegistryError::new(LIBRARY, "read file", detail));
    let Some(mut file) = vfs.open(path).map_err(OpenError::Host)? else {
        return Ok(None);
    };
    let size = file.size().map_err(failed)?;
    if size > MOVIE_LIMIT {
        return Err(too_large(size));
    }
    let mut bytes = vec![0u8; size as usize];
    let mut at = 0usize;
    while at < bytes.len() {
        match file.read_at(at as u64, &mut bytes[at..]).map_err(failed)? {
            0 => return Err(failed(format!("{path}: ends at {at} of {size} bytes"))),
            got => at += got,
        }
    }
    Ok(Some(bytes))
}
