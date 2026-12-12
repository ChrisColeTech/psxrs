//! `sceVideodecDecode`, `Flush`, `Reset` and `DeleteDecoder`: the calls that use a decoder.
//! The picture info's AVC fields are the copy's crops: the padded pitch and height less the
//! decoded size. reference-matched: shadPS4 `libraries/videodec/videodec_impl.cpp:98-131`.

use super::memory::{int, put_u8, put_u32, put_u64, u64_at};
use super::{
    API_FAIL, ARGUMENT_POINTER, AU_POINTER, AU_SIZE, CODEC_H264, CTRL_BYTES, FRAME_BUFFER_SIZE,
    FRAME_BYTES, FRAME_POINTER, HANDLE, INPUT_BYTES, STRUCT_SIZE, State, poisoned,
};
use crate::videodec::Picture;
use crate::{Args, RegistryError, Value};

/// `OrbisVideodecPictureInfo`'s size and the byte offsets inside its 64-byte AVC info.
const PICTURE_BYTES: u64 = 112;
const PICTURE_COLOUR: u64 = 48 + 14;
const PICTURE_CROPS: u64 = 48 + 18;
const ALIGN16: u64 = 16;

/// `OrbisVideodecInputData`'s access unit: its address, size, pts and attached value.
struct Unit {
    address: u64,
    size: u64,
    pts: u64,
    attached: u64,
}

/// `sceVideodecDecode(ctrl, input, frame buffer, picture info)`.
pub(super) fn decode(state: &State, args: &dyn Args) -> Result<Value, RegistryError> {
    let (ctrl, input, frame, out) = (int(args, 0), int(args, 1), int(args, 2), int(args, 3));
    if ctrl == 0 || input == 0 || frame == 0 || out == 0 {
        return Ok(Value::Integer(ARGUMENT_POINTER));
    }
    if u64_at(args, ctrl, 0)? != CTRL_BYTES
        || u64_at(args, input, 0)? != INPUT_BYTES
        || u64_at(args, frame, 0)? != FRAME_BYTES
    {
        return Ok(Value::Integer(STRUCT_SIZE));
    }
    let unit = Unit {
        address: u64_at(args, input, 8)?,
        size: u64_at(args, input, 16)?,
        pts: u64_at(args, input, 24)?,
        attached: u64_at(args, input, 40)?,
    };
    if unit.address == 0 {
        return Ok(Value::Integer(AU_POINTER));
    }
    if unit.size == 0 {
        return Ok(Value::Integer(AU_SIZE));
    }
    run(state, args, (ctrl, frame, out), Some(unit))
}

/// `sceVideodecFlush(ctrl, frame buffer, picture info)`: no input, one held picture a call.
/// reference-matched: shadPS4 `libraries/videodec/videodec.h:99-101`, `videodec.cpp:109-131`.
pub(super) fn flush(state: &State, args: &dyn Args) -> Result<Value, RegistryError> {
    let (ctrl, frame, out) = (int(args, 0), int(args, 1), int(args, 2));
    if ctrl == 0 || frame == 0 || out == 0 {
        return Ok(Value::Integer(ARGUMENT_POINTER));
    }
    if u64_at(args, ctrl, 0)? != CTRL_BYTES
        || u64_at(args, frame, 0)? != FRAME_BYTES
        || u64_at(args, out, 0)? != PICTURE_BYTES
    {
        return Ok(Value::Integer(STRUCT_SIZE));
    }
    run(state, args, (ctrl, frame, out), None)
}

/// `Decode` (with its unit) and `Flush` (without) share everything but the call into the
/// decoder.
fn run(
    state: &State,
    args: &dyn Args,
    (ctrl, frame, out): (u64, u64, u64),
    unit: Option<Unit>,
) -> Result<Value, RegistryError> {
    let frame_size = u64_at(args, frame, 16)?;
    let handle = u64_at(args, ctrl, 8)? as u32;
    let target = u64_at(args, frame, 8)?;
    if target == 0 {
        return Ok(Value::Integer(FRAME_POINTER));
    }
    let mut decoders = state.decoders.lock().map_err(|_| poisoned())?;
    let Some(decoder) = decoders.get_mut(&handle) else {
        return Ok(Value::Integer(HANDLE));
    };
    let began = super::trace::start();
    let mut scratch = vec![0u8; usize::try_from(frame_size).unwrap_or(0)];
    let decoded = match &unit {
        None => decoder.flush(&mut scratch),
        Some(unit) => {
            let mut au = vec![0u8; usize::try_from(unit.size).unwrap_or(0)];
            args.read_memory(unit.address, &mut au)?;
            decoder.decode(&au, unit.pts, unit.attached, &mut scratch)
        }
    };
    let picture = match decoded {
        Ok(picture) => picture,
        Err(_) => return Ok(Value::Integer(API_FAIL)),
    };
    if let Some(picture) = &picture {
        let needed = u64::from(picture.pitch) * u64::from(picture.padded_height) * 3 / 2;
        if needed > frame_size {
            return Ok(Value::Integer(FRAME_BUFFER_SIZE));
        }
        let bytes = usize::try_from(needed).unwrap_or(0);
        args.write_memory(target, &scratch[..bytes])?;
    }
    write_picture(args, out, picture.as_ref())?;
    let traced = unit.map(|unit| (unit.size, unit.pts, unit.attached));
    super::trace::line(began, handle, traced, picture.as_ref());
    Ok(Value::Integer(0))
}

pub(super) fn reset(state: &State, args: &dyn Args) -> Result<Value, RegistryError> {
    with_decoder(state, args, |decoder| decoder.reset())
}

pub(super) fn delete(state: &State, args: &dyn Args) -> Result<Value, RegistryError> {
    let ctrl = int(args, 0);
    if ctrl == 0 {
        return Ok(Value::Integer(ARGUMENT_POINTER));
    }
    if u64_at(args, ctrl, 0)? != CTRL_BYTES {
        return Ok(Value::Integer(STRUCT_SIZE));
    }
    let handle = u64_at(args, ctrl, 8)? as u32;
    state
        .decoders
        .lock()
        .map_err(|_| poisoned())?
        .remove(&handle);
    Ok(Value::Integer(0))
}

fn with_decoder(
    state: &State,
    args: &dyn Args,
    call: impl FnOnce(&mut dyn crate::videodec::VideoDecoder),
) -> Result<Value, RegistryError> {
    let ctrl = int(args, 0);
    if ctrl == 0 {
        return Ok(Value::Integer(ARGUMENT_POINTER));
    }
    if u64_at(args, ctrl, 0)? != CTRL_BYTES {
        return Ok(Value::Integer(STRUCT_SIZE));
    }
    let handle = u64_at(args, ctrl, 8)? as u32;
    if let Some(decoder) = state
        .decoders
        .lock()
        .map_err(|_| poisoned())?
        .get_mut(&handle)
    {
        call(decoder.as_mut());
    }
    Ok(Value::Integer(0))
}

/// The picture info the title reads: always the size, then the picture when there is one.
fn write_picture(
    args: &dyn Args,
    out: u64,
    picture: Option<&Picture>,
) -> Result<(), RegistryError> {
    put_u64(args, out, 0, PICTURE_BYTES)?;
    let Some(picture) = picture else {
        return put_u32(args, out, 8, 0);
    };
    put_u32(args, out, 8, 1)?;
    put_u32(args, out, 12, CODEC_H264)?;
    put_u32(
        args,
        out,
        16,
        super::align(u64::from(picture.width), ALIGN16) as u32,
    )?;
    put_u32(args, out, 20, picture.pitch)?;
    put_u32(args, out, 24, picture.padded_height)?;
    put_u32(args, out, 28, 0)?;
    put_u64(args, out, 32, picture.pts)?;
    put_u64(args, out, 40, picture.attached)?;
    put_u8(args, out + PICTURE_COLOUR, 0)?;
    for (offset, value) in [
        (PICTURE_CROPS, 0),
        (PICTURE_CROPS + 4, picture.pitch - picture.width),
        (PICTURE_CROPS + 8, 0),
        (PICTURE_CROPS + 12, picture.padded_height - picture.height),
    ] {
        put_u32(args, out, offset, value)?;
    }
    Ok(())
}
