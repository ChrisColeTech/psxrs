//! `sceVideoOutRegisterBuffers2(handle, set, first slot, buffers *, count, attribute *,
//! category, option)` (the last two are on the stack; the category is 32 bits, and the rest of
//! its stack slot is not part of it). `buffers` holds 32 bytes a buffer: its address, its
//! metadata address, and two reserved words. The attribute is the one
//! `sceVideoOutSetBufferAttribute2` fills. The buffers join the VideoOut port's slots and the
//! set is an attribute group, as with `sceVideoOutRegisterBuffers`.
//!
//! **Implemented for what Tetris Forever registers** (set 0, see the constants): blue, green,
//! red and alpha bytes, sRGB, in tiling mode 0, uncompressed. Any other format, tiling mode,
//! option, category or metadata is refused by name, before anything is registered.
//!
//! The group's record keeps what is the PS5's own (`Attribute::ps5`), and goes with the group.
//! **A flip of these buffers stops by name** (`check_flip`, which reads that record). Their
//! tiling is not the PS4's, and the graphics host reads a tiled buffer with the PS4's.
//!
//! reference-matched: rps5e `videoout/exports.rs:1228-1342` (the checks, their order and codes;
//! the 32-byte entries; the row length is the width) and AnyPS5
//! `libSceVideoOut/src/Buffer.cpp:35-77,79-86,173-208` (the same checks, most of which stop
//! there; this format is the PS4's `0x80000000`, and the reserved fields must be zero). They
//! differ on the result for another set (rps5e: the set; AnyPS5: 0), so only set 0 is taken.

use std::sync::Arc;

use crate::video_out_constants::*;
use crate::video_out_port::{Attribute, Ps5Display, Service, State, is_port};
use crate::{Args, Registry, RegistryError, Value};

const NAME: &str = "sceVideoOutRegisterBuffers2";
const INVALID_OPTION: u64 = 0x8029_001a;
const ATTRIBUTE_WORDS: usize = 20;
const ENTRY_WORDS: usize = 8;

/// The 64-bit format word and what it is as the PS4's, which `Surface` carries.
const FORMAT: (u64, u32) = (0x8000_0000_0000_0000, 0x8000_0000);
const TILING: u32 = 0;
/// Buffers are in 64 KiB blocks (AnyPS5 `Execution/src/DisplayBuffer.cpp:147-148`).
const ALIGNMENT: u64 = 0x1_0000;

pub(super) fn register(registry: &mut Registry, state: &State) -> Result<(), RegistryError> {
    let service = Arc::clone(state);
    registry.register_with_arity(
        LIBRARY,
        "rKBUtgRrtbk",
        NAME,
        8,
        Arc::new(move |args| register_buffers(args, &service).map(Value::Integer)),
    )
}

/// Refuses a flip of a PS5 buffer by name.
pub(super) fn check_flip(service: &Service, index: i32) -> Result<(), RegistryError> {
    let port = service.port()?;
    let slot = usize::try_from(index)
        .ok()
        .and_then(|index| port.slots.get(index).copied().flatten());
    let group = slot.and_then(|(group, _)| port.groups.get(group).copied().flatten());
    match group.and_then(|group| group.ps5) {
        Some(display) => Err(refuse(format!(
            "a flip of buffer {index}: PS5 display buffers (format {:#018x}, tiling mode {}) \
             are not shown yet",
            display.pixel_format, display.tiling_mode
        ))),
        None => Ok(()),
    }
}

fn refuse(detail: String) -> RegistryError {
    RegistryError::new("Unimplemented", NAME, detail)
}

/// The attribute as a group, if it is one this port takes.
fn group(words: &[u32]) -> Result<Attribute, RegistryError> {
    let wide = |at: usize| u64::from(words[at]) | u64::from(words[at + 1]) << 32;
    let (tiling, width, height) = (words[1], words[3], words[4]);
    let (option, format) = (wide(6), wide(8));
    if format != FORMAT.0 {
        return Err(refuse(format!("pixel format {format:#018x}")));
    }
    if tiling != TILING {
        return Err(refuse(format!("tiling mode {tiling}")));
    }
    if option != 0 {
        return Err(refuse(format!("buffer option {option:#x}")));
    }
    // Reserved, aspect ratio, pitch, clear colour, compression control and reserved words.
    let others = [0, 2, 5].into_iter().chain(10..ATTRIBUTE_WORDS);
    if let Some(at) = others.into_iter().find(|at| words[*at] != 0) {
        let detail = format!("attribute word at {:#x} is {:#x}", at * 4, words[at]);
        return Err(refuse(detail));
    }
    if width == 0 || height == 0 {
        return Err(refuse(format!("a {width} x {height} buffer")));
    }
    let display = Ps5Display {
        pixel_format: format,
        tiling_mode: tiling,
        option,
        dcc_control: words[12],
        dcc_clear_color: wide(10),
    };
    Ok(Attribute {
        ps5: Some(display),
        pixel_format: FORMAT.1,
        tiling_mode: TILING as i32,
        width,
        height,
        pitch: width,
        ..Attribute::default()
    })
}

fn register_buffers(args: &dyn Args, service: &State) -> Result<u64, RegistryError> {
    let value = |index| args.integer(index).unwrap_or(0);
    let stack = |index| args.stack(index).unwrap_or(0);
    let (set, start, count) = (value(1) as i32, value(2) as i32, value(4) as i32);
    let (buffers, attribute) = (value(3), value(5));
    let mut port = service.port()?;
    if !is_port(args, 0) || !port.open {
        return Ok(INVALID_HANDLE);
    }
    if buffers == 0 {
        return Ok(INVALID_ADDRESS);
    }
    if attribute == 0 {
        return Ok(INVALID_OPTION);
    }
    let limit = BUFFERS as i32;
    if !(0..limit).contains(&start) || !(1..=limit - start).contains(&count) {
        return Ok(INVALID_VALUE);
    }
    let (category, option) = (stack(0) as u32, stack(1));
    if set != 0 || category != 0 || option != 0 {
        let detail = format!("set {set}, category {category}, option {option:#x}");
        return Err(refuse(detail));
    }
    let group = group(&crate::gnm_packets::read(args, attribute, ATTRIBUTE_WORDS)?)?;
    let words = crate::gnm_packets::read(args, buffers, count as usize * ENTRY_WORDS)?;
    let mut addresses = Vec::new();
    for (index, entry) in words.as_chunks::<ENTRY_WORDS>().0.iter().enumerate() {
        let address = u64::from(entry[0]) | u64::from(entry[1]) << 32;
        let placed = address != 0 && address.is_multiple_of(ALIGNMENT);
        if !placed || entry[2..].iter().any(|word| *word != 0) {
            let detail = format!(
                "buffer {index}: address {address:#x}, then {:x?}",
                &entry[2..]
            );
            return Err(refuse(detail));
        }
        addresses.push(address);
    }
    let first = start as usize;
    if port.slots[first..first + addresses.len()]
        .iter()
        .any(Option::is_some)
    {
        return Ok(SLOT_OCCUPIED);
    }
    if port.groups[0].is_some() {
        return Ok(RESOURCE_BUSY);
    }
    port.groups[0] = Some(group);
    for (slot, address) in (first..).zip(addresses) {
        port.slots[slot] = Some((0, address));
        service.set_label(&port, slot as i32, 0)?;
        if let Some(surface) = port.surface(slot) {
            service.host.register_surface(&surface)?;
        }
    }
    Ok(0)
}
