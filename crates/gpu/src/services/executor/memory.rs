//! The packets whose effect is on guest memory or on the CPU: data writes, the end-of-pipe and
//! end-of-shader fences, flush events and waits.
//! reference-matched: shadPS4Plus `video_core/amdgpu/pm4_cmds.h:324-337` (data and interrupt
//! selects), `:357-435` (event types and indexes), `:437-510` (end of pipe), `:642-714` (wait),
//! `:716-747` (write data), `:749-797` (end of shader);
//! `liverpool.cpp:598-615, 617-642, 676-687, 726-741`.

use std::time::{Instant, SystemTime, UNIX_EPOCH};

use os::GuestAccess;

use crate::constants::opcodes::{
    GPU_CORE_CLOCK_HZ, OCCLUSION_PAIRS, OCCLUSION_STEP, OCCLUSION_VALID, PIXEL_PIPE_STAT_CONTROL,
    PIXEL_PIPE_STAT_DUMP, PIXEL_PIPE_STAT_RESET, WAIT_LIMIT,
};
use crate::model::Registers;

pub(super) fn words<const N: usize>(body: &[u32]) -> Result<[u32; N], String> {
    body.get(..N)
        .and_then(|words| words.try_into().ok())
        .ok_or_else(|| format!("the packet has {} words, {N} are needed", body.len()))
}

pub(super) fn store(memory: &dyn GuestAccess, address: u64, bytes: &[u8]) -> Result<(), String> {
    crate::services::measured::write(address, bytes.len());
    crate::services::write_watch::note("a driver data write", address, bytes.len());
    memory
        .write(address, bytes)
        .map_err(|error| error.to_string())
}

/// `IT_WRITE_DATA`: the words after the control word and the address go to memory.
pub(super) fn write_data(body: &[u32], memory: &dyn GuestAccess) -> Result<(), String> {
    let [control, low, high] = words(body)?;
    let destination = control >> 8 & 0xf;
    if !matches!(destination, 2 | 5) || control & 1 << 16 != 0 {
        return Err(format!("a data write with control {control:#x}"));
    }
    let bytes: Vec<u8> = body[3..]
        .iter()
        .flat_map(|word| word.to_le_bytes())
        .collect();
    store(memory, u64::from(low) | u64::from(high) << 32, &bytes)
}

/// `IT_EVENT_WRITE`: a flush or a state event. Of the ones that sample counters into memory,
/// the occlusion query's pixel-pipe events are done as shadPS4 does them (`OCCLUSION_*`,
/// `counter` is the running count); the rest are refused by name.
pub(super) fn event(
    body: &[u32],
    counter: &mut u64,
    memory: &dyn GuestAccess,
) -> Result<(), String> {
    let [control] = words(body)?;
    let (kind, index) = (control & 0x3f, control >> 8 & 0xf);
    match (index, kind) {
        (1, PIXEL_PIPE_STAT_CONTROL | PIXEL_PIPE_STAT_RESET) => Ok(()),
        (1, PIXEL_PIPE_STAT_DUMP) => {
            let [_, low, high] = words(body)?;
            let address = u64::from(low) | u64::from(high) << 32;
            let count = (*counter | OCCLUSION_VALID).to_le_bytes();
            for pair in 0..OCCLUSION_PAIRS {
                store(memory, address + pair * 16, &count)?;
            }
            *counter += OCCLUSION_STEP;
            Ok(())
        }
        (1..=3, _) => Err(format!("event {kind} samples counters (index {index})")),
        _ => Ok(()),
    }
}

/// `IT_EVENT_WRITE_EOP`: writes the fence value the packet selects; true when it also raises
/// the end-of-pipe interrupt.
pub(super) fn end_of_pipe(body: &[u32], memory: &dyn GuestAccess) -> Result<bool, String> {
    let [_, low, control, data_low, data_high] = words(body)?;
    let address = u64::from(low) | u64::from(control & 0xffff) << 32;
    let data = u64::from(data_low) | u64::from(data_high) << 32;
    let (interrupt, select) = (control >> 24 & 3, control >> 29);
    match select {
        0 => {}
        1 => store(memory, address, &data_low.to_le_bytes())?,
        2 => store(memory, address, &data.to_le_bytes())?,
        3 | 4 => {
            let now = SystemTime::now().duration_since(UNIX_EPOCH);
            let nanoseconds = now.map_err(|error| error.to_string())?.as_nanos();
            // 3 is the clock in nanoseconds; 4 counts cycles of the GPU's core clock.
            let clock = match select {
                3 => nanoseconds,
                _ => nanoseconds * GPU_CORE_CLOCK_HZ / 1_000_000_000,
            } as u64;
            store(memory, address, &clock.to_le_bytes())?;
        }
        other => return Err(format!("an end-of-pipe data select of {other}")),
    }
    match interrupt {
        0 => Ok(false),
        1 if select != 0 => Err("an interrupt-only end of pipe that writes data".to_owned()),
        1 | 2 => Ok(true),
        other => Err(format!("an end-of-pipe interrupt select of {other}")),
    }
}

/// `IT_EVENT_WRITE_EOS`: the fence form writes one word once the draws before it are done.
/// It is the end-of-pipe write of that word (data select 1, no interrupt), so it is sent and
/// put off with the end-of-pipe writes, in packet order (`deferred.rs`), and nothing waits.
pub(super) fn end_of_shader(body: &[u32]) -> Result<[u32; 5], String> {
    let [_, low, control, data] = words(body)?;
    match control >> 29 {
        2 => Ok([0, low, (control & 0xffff) | 1 << 29, data, 0]),
        other => Err(format!("an end-of-shader command of {other}")),
    }
}

#[path = "memory_queued.rs"]
mod queued;
pub(super) use queued::queued_write;

#[path = "memory_release.rs"]
mod release;
pub(crate) use release::{release_gds_range, release_mem};

/// `IT_WAIT_REG_MEM`: blocks until the word at the address (or the register) compares as asked.
/// Whether a wait's compare function (`control`'s low bits) holds for the masked `value`.
pub(super) fn compare(control: u32, value: u32, reference: u32) -> Result<bool, String> {
    Ok(match control & 7 {
        0 => true,
        1 => value < reference,
        2 => value <= reference,
        3 => value == reference,
        4 => value != reference,
        5 => value >= reference,
        6 => value > reference,
        other => return Err(format!("a wait with compare function {other}")),
    })
}

pub(super) fn wait(
    body: &[u32],
    registers: &Registers,
    memory: &dyn GuestAccess,
) -> Result<(), String> {
    let [control, low, high, reference, mask] = words(body)?;
    let address = u64::from(low & !3) | u64::from(high) << 32;
    let in_memory = control & 1 << 4 != 0;
    let started = Instant::now();
    loop {
        let value = if in_memory {
            let mut bytes = [0u8; 4];
            let read = memory.read(address, &mut bytes);
            read.map_err(|error| error.to_string())?;
            u32::from_le_bytes(bytes)
        } else {
            registers.get(low & 0xffff)
        } & mask;
        if compare(control, value, reference)? {
            return Ok(());
        }
        if !in_memory || started.elapsed() > WAIT_LIMIT {
            return Err(format!(
                "a wait on {address:#x} for {reference:#x} (mask {mask:#x}, function {}) was \
                 not met; the value is {value:#x}",
                control & 7
            ));
        }
        let sleep = || std::thread::sleep(std::time::Duration::from_millis(1));
        crate::services::measured::spent(crate::services::measured::Span::WaitSleeps, sleep);
    }
}
