//! Display buffers: `sceVideoOutSetBufferAttribute` (fills the 40-byte attribute in guest
//! memory), `sceVideoOutRegisterBuffers` (a free attribute group takes the attribute and the slots
//! `start..start + count` take the addresses; the group index is the result; each slot's label
//! is reset and the surface is announced to the GPU), `sceVideoOutUnregisterBuffers` (a group and
//! its slots are released) and `sceVideoOutGetBufferLabelAddress` (the label page; answers 16).
//! reference-matched: shadPS4Plus `videoout/video_out.cpp:24-41, 104-115, 286-306` and
//! `driver.cpp:76-155` (the checks in this order: no free group NO_EMPTY_SLOT; a range past 16
//! INVALID_VALUE; a taken slot SLOT_OCCUPIED; non-zero reserved fields INVALID_VALUE; a non-zero
//! aspect ratio INVALID_ASPECT_RATIO; width above pitch INVALID_PITCH; a tiling mode other than
//! 0 or 1 INVALID_TILING_MODE).

use std::sync::Arc;

use crate::video_out_constants::*;
use crate::video_out_port::{Attribute, State, is_port};
use crate::{Args, Registry, RegistryError, Value};

pub(crate) fn register(registry: &mut Registry, state: &State) -> Result<(), RegistryError> {
    registry.register_with_arity(
        LIBRARY,
        "i6-sR91Wt-4",
        "sceVideoOutSetBufferAttribute",
        7,
        Arc::new(set_attribute),
    )?;
    let service = Arc::clone(state);
    registry.register(
        LIBRARY,
        "w3BY+tAEiQY",
        "sceVideoOutRegisterBuffers",
        Arc::new(move |args| register_buffers(args, &service).map(Value::Integer)),
    )?;
    let service = Arc::clone(state);
    registry.register(
        LIBRARY,
        "N5KDtkIjjJ4",
        "sceVideoOutUnregisterBuffers",
        Arc::new(move |args| unregister(args, &service).map(Value::Integer)),
    )?;
    let service = Arc::clone(state);
    registry.register(
        LIBRARY,
        "OcQybQejHEY",
        "sceVideoOutGetBufferLabelAddress",
        Arc::new(move |args| {
            let output = args.integer(1).unwrap_or(0);
            if output == 0 {
                return Ok(Value::Integer(INVALID_ADDRESS));
            }
            if !is_port(args, 0) {
                return Ok(Value::Integer(INVALID_HANDLE));
            }
            let labels = service.port()?.labels;
            args.write_memory(output, &labels.to_le_bytes())?;
            Ok(Value::Integer(BUFFERS as u64))
        }),
    )
}

fn word(args: &dyn Args, index: usize) -> u32 {
    args.integer(index).unwrap_or(0) as u32
}

fn set_attribute(args: &dyn Args) -> Result<Value, RegistryError> {
    let pitch = args.stack(0).unwrap_or(0) as u32;
    let fields = [
        word(args, 1),
        word(args, 2),
        word(args, 3),
        word(args, 4),
        word(args, 5),
        pitch,
    ];
    let mut bytes = [0u8; ATTRIBUTE_BYTES];
    for (index, field) in fields.iter().enumerate() {
        bytes[index * 4..index * 4 + 4].copy_from_slice(&field.to_le_bytes());
    }
    args.write_memory(args.integer(0).unwrap_or(0), &bytes)?;
    Ok(Value::Integer(0))
}

fn read_attribute(args: &dyn Args, address: u64) -> Result<Attribute, RegistryError> {
    let mut bytes = [0u8; ATTRIBUTE_BYTES];
    args.read_memory(address, &mut bytes)?;
    let field = |index: usize| {
        u32::from_le_bytes([
            bytes[index * 4],
            bytes[index * 4 + 1],
            bytes[index * 4 + 2],
            bytes[index * 4 + 3],
        ])
    };
    Ok(Attribute {
        ps5: None,
        pixel_format: field(0),
        tiling_mode: field(1) as i32,
        aspect_ratio: field(2) as i32,
        width: field(3),
        height: field(4),
        pitch: field(5),
        option: field(6),
        reserved0: field(7),
        reserved1: u64::from(field(8)) | u64::from(field(9)) << 32,
    })
}

fn register_buffers(args: &dyn Args, service: &State) -> Result<u64, RegistryError> {
    let (addresses, attribute) = (args.integer(2).unwrap_or(0), args.integer(4).unwrap_or(0));
    if addresses == 0 || attribute == 0 {
        return Ok(INVALID_ADDRESS);
    }
    let mut port = service.port()?;
    if !is_port(args, 0) || !port.open {
        return Ok(INVALID_HANDLE);
    }
    let (start, count) = (word(args, 1) as i32, word(args, 3) as i32);
    let Some(group) = port.groups.iter().position(Option::is_none) else {
        return Ok(NO_EMPTY_SLOT);
    };
    let limit = BUFFERS as i32;
    if start < 0 || start > limit || count > limit || start.saturating_add(count) > limit {
        return Ok(INVALID_VALUE);
    }
    let range = start as usize..(start + count.max(0)) as usize;
    if port.slots[range.clone()].iter().any(Option::is_some) {
        return Ok(SLOT_OCCUPIED);
    }
    let attribute = read_attribute(args, attribute)?;
    if attribute.reserved0 != 0 || attribute.reserved1 != 0 {
        return Ok(INVALID_VALUE);
    }
    if attribute.aspect_ratio != 0 {
        return Ok(INVALID_ASPECT_RATIO);
    }
    if attribute.width > attribute.pitch {
        return Ok(INVALID_PITCH);
    }
    if !(0..=TILING_LINEAR).contains(&attribute.tiling_mode) {
        return Ok(INVALID_TILING_MODE);
    }
    port.groups[group] = Some(attribute);
    for (offset, slot) in range.enumerate() {
        let mut address = [0u8; 8];
        args.read_memory(addresses + offset as u64 * 8, &mut address)?;
        port.slots[slot] = Some((group, u64::from_le_bytes(address)));
        service.set_label(&port, slot as i32, 0)?;
        if let Some(surface) = port.surface(slot) {
            service.host.register_surface(&surface)?;
        }
    }
    Ok(group as u64)
}

fn unregister(args: &dyn Args, service: &State) -> Result<u64, RegistryError> {
    let mut port = service.port()?;
    if !is_port(args, 0) || !port.open {
        return Ok(INVALID_HANDLE);
    }
    let group = word(args, 1) as usize;
    if group >= GROUPS || port.groups[group].is_none() {
        return Ok(INVALID_VALUE);
    }
    port.groups[group] = None;
    for slot in port.slots.iter_mut() {
        if slot.is_some_and(|(owner, _)| owner == group) {
            *slot = None;
        }
    }
    Ok(0)
}
