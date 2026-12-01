//! VideoOut events on kernel event queues: `sceVideoOutAddFlipEvent`, `...AddVblankEvent`,
//! `...DeleteFlipEvent`, `...DeleteVblankEvent`, and the readers over a delivered
//! `SceKernelEvent`: `sceVideoOutGetEventId` (the queue's id 6 reads as 0, flip; 7 as 1, vblank),
//! `...GetEventData` (the flip argument: the data from bit 16, sign-extended for a flip with
//! data) and `...GetEventCount` (bits 12-15 of the data).
//! reference-matched: shadPS4Plus `videoout/video_out.cpp:43-102` (handle INVALID_HANDLE before
//! the queue check INVALID_EVENT_QUEUE; the event's ident, filter and udata), `:157-201`
//! (null event INVALID_ADDRESS, a non-VideoOut filter INVALID_EVENT, an id that is neither
//! INVALID_EVENT), `kernel/equeue.h:74-78` (the data's bit fields).

use std::sync::Arc;

use crate::event_queue_system::{FILTER_VIDEO_OUT, add, remove};
use crate::startup_event_queues::BAD_HANDLE;
use crate::video_out_constants::*;
use crate::video_out_port::{State, is_port};
use crate::{Args, Registry, RegistryError, Value};

type Reader = fn(&dyn Args, &[u8; 32]) -> Result<u64, RegistryError>;

pub(crate) fn register(registry: &mut Registry, state: &State) -> Result<(), RegistryError> {
    let changes = [
        ("HXzjK9yI30k", "sceVideoOutAddFlipEvent", EVENT_FLIP, true),
        (
            "Xru92wHJRmg",
            "sceVideoOutAddVblankEvent",
            EVENT_VBLANK,
            true,
        ),
        (
            "-Ozn0F1AFRg",
            "sceVideoOutDeleteFlipEvent",
            EVENT_FLIP,
            false,
        ),
        (
            "oNOQn3knW6s",
            "sceVideoOutDeleteVblankEvent",
            EVENT_VBLANK,
            false,
        ),
    ];
    for (nid, name, ident, adding) in changes {
        let service = Arc::clone(state);
        registry.register(
            LIBRARY,
            nid,
            name,
            Arc::new(move |args| change(args, &service, ident, adding).map(Value::Integer)),
        )?;
    }
    let readers: [(&str, &str, Reader); 3] = [
        ("U2JJtSqNKZI", "sceVideoOutGetEventId", |_, event| {
            Ok(match ident(event) {
                EVENT_FLIP => PUBLIC_FLIP,
                EVENT_VBLANK => PUBLIC_VBLANK,
                _ => INVALID_EVENT,
            })
        }),
        ("rWUTcKdkUzQ", "sceVideoOutGetEventData", |args, event| {
            let output = args.integer(1).unwrap_or(0);
            if output == 0 {
                return Ok(INVALID_ADDRESS);
            }
            let data = data(event);
            let mut value = data >> 16;
            if ident(event) == EVENT_FLIP && data != 0 {
                value |= 0xffff_0000_0000_0000;
            }
            args.write_memory(output, &value.to_le_bytes())?;
            Ok(0)
        }),
        ("Mt4QHHkxkOc", "sceVideoOutGetEventCount", |_, event| {
            Ok((data(event) >> 12) & 0xf)
        }),
    ];
    for (nid, name, reader) in readers {
        registry.register_with_arity(
            LIBRARY,
            nid,
            name,
            2,
            Arc::new(move |args| {
                let address = args.integer(0).unwrap_or(0);
                if address == 0 {
                    return Ok(Value::Integer(INVALID_ADDRESS));
                }
                let mut event = [0u8; 32];
                args.read_memory(address, &mut event)?;
                if i16::from_le_bytes([event[8], event[9]]) != FILTER_VIDEO_OUT {
                    return Ok(Value::Integer(INVALID_EVENT));
                }
                reader(args, &event).map(Value::Integer)
            }),
        )?;
    }
    Ok(())
}

fn ident(event: &[u8; 32]) -> u64 {
    u64::from_le_bytes([
        event[0], event[1], event[2], event[3], event[4], event[5], event[6], event[7],
    ])
}

fn data(event: &[u8; 32]) -> u64 {
    u64::from_le_bytes([
        event[16], event[17], event[18], event[19], event[20], event[21], event[22], event[23],
    ])
}

fn change(
    args: &dyn Args,
    service: &State,
    ident: u64,
    adding: bool,
) -> Result<u64, RegistryError> {
    if !is_port(args, 1) {
        return Ok(INVALID_HANDLE);
    }
    let queue = args.integer(0).unwrap_or(0);
    let queues = &service.kernel.queues;
    let known = if adding {
        add(
            queues,
            queue,
            ident,
            FILTER_VIDEO_OUT,
            args.integer(2).unwrap_or(0),
        )? != BAD_HANDLE
    } else {
        remove(queues, queue, ident, FILTER_VIDEO_OUT)?
    };
    if !known {
        return Ok(INVALID_EVENT_QUEUE);
    }
    let mut port = service.port()?;
    let list = if ident == EVENT_FLIP {
        &mut port.flip_queues
    } else {
        &mut port.vblank_queues
    };
    list.retain(|handle| *handle != queue);
    if adding {
        list.push(queue);
    }
    Ok(0)
}
