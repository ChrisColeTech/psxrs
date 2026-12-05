//! `Initialize`, users, the speaker information, speaker arrays and the 3D latency.
//!
//! - `Initialize()`: a second call is ALREADY_INITIALIZED (AnyPS5; rps5e answers 0 twice).
//! - `UserCreate(userId, *handle)`: handles count from 1; a null out is INVALID_PARAM, user
//!   -1 INVALID_USER (rps5e). `UserDestroy(handle)`: an unknown one INVALID_PARAM, one with
//!   ports BUSY (rps5e; AnyPS5 always 0).
//! - `GetSpeakerInfo(*info, flags)`: not initialized, then a null pointer, then flags past 1;
//!   a TV with front left and right at +/-30 degrees (rps5e, its hardware notes).
//! - `GetSpeakerArrayMemorySize(n, is3d, isAmbisonics)`: rps5e's size (AnyPS5's fixed one is
//!   smaller, so a title's memory sized by either holds the array).
//! - `SpeakerArrayCreate(*handle, vbap, ambisonics)`: AnyPS5's VBAP block (positions at 0,
//!   speakers at 8, is3d at 0xc, memory at 0x10, its size at 0x18); the handle is the memory.
//!   `SpeakerArrayDestroy(handle)`: 0 (both references).
//! - `Set3DLatency(user, output, latency)`: kept per user and output; output past 2 is
//!   INVALID_PARAM, a seventeenth pair PORT_FULL (rps5e).

use super::{
    ALREADY_INITIALIZED, AudioOut2, INVALID_PARAM, INVALID_POINTER, INVALID_USER, NOT_INITIALIZED,
    PORT_FULL, arg, read, u32_at, u64_at, write,
};
use crate::{Args, RegistryError};

const SPEAKER_INFO_BYTES: usize = 0x50;
const SPEAKER_ANGLES_AT: usize = 0x10;
const FRONT_LEFT_RIGHT: u32 = 0b11;
const SPEAKERS_MAX: u32 = 32;
const POSITION_BYTES: usize = 12;
const VBAP_BYTES: usize = 0x24;
const LATENCIES_MAX: usize = 16;
const OUTPUT_LAST: u32 = 2;
const NO_USER: u32 = u32::MAX;

/// Bytes a speaker array of `speakers` takes (rps5e `speaker_array_memory_size`).
pub(crate) fn array_bytes(speakers: u32, three_d: bool, ambisonics: bool) -> u64 {
    let speakers = u64::from(speakers.clamp(1, SPEAKERS_MAX));
    let each = if ambisonics { 0x100 } else { 0x40 };
    0x400 + speakers * each + if three_d { 0x200 } else { 0 }
}

impl AudioOut2 {
    pub(super) fn initialize(&self, _: &dyn Args) -> Result<u64, RegistryError> {
        let mut state = self.lock("sceAudioOut2Initialize")?;
        let already = std::mem::replace(&mut state.initialized, true);
        Ok(if already { ALREADY_INITIALIZED } else { 0 })
    }

    pub(super) fn user_create(&self, args: &dyn Args) -> Result<u64, RegistryError> {
        let (user, out) = (arg(args, 0) as u32, arg(args, 1));
        if out == 0 {
            return Ok(INVALID_PARAM);
        }
        if user == NO_USER {
            return Ok(INVALID_USER);
        }
        let mut state = self.lock("sceAudioOut2UserCreate")?;
        let handle = state.next_user.max(1);
        if !write(args, out, &handle.to_le_bytes()) {
            return Ok(INVALID_POINTER);
        }
        state.next_user = handle + 1;
        state.users.push(handle);
        Ok(0)
    }

    pub(super) fn user_destroy(&self, args: &dyn Args) -> Result<u64, RegistryError> {
        let handle = arg(args, 0);
        let mut state = self.lock("sceAudioOut2UserDestroy")?;
        let Some(index) = state.users.iter().position(|user| *user == handle) else {
            return Ok(INVALID_PARAM);
        };
        if state.ports.iter().any(|port| port.user == handle) {
            return Ok(super::BUSY);
        }
        state.users.remove(index);
        Ok(0)
    }

    pub(super) fn speaker_info(&self, args: &dyn Args) -> Result<u64, RegistryError> {
        if !self.lock("sceAudioOut2GetSpeakerInfo")?.initialized {
            return Ok(NOT_INITIALIZED);
        }
        let (out, flags) = (arg(args, 0), arg(args, 1) as u32);
        if out == 0 {
            return Ok(INVALID_POINTER);
        }
        if flags > 1 {
            return Ok(INVALID_PARAM);
        }
        let mut info = [0u8; SPEAKER_INFO_BYTES];
        info[4..8].copy_from_slice(&FRONT_LEFT_RIGHT.to_le_bytes());
        for speaker in 0..16 {
            let (azimuth, elevation): (i16, i16) = match speaker {
                0 => (30, 0),
                1 => (-30, 0),
                _ => (-360, -360),
            };
            let at = SPEAKER_ANGLES_AT + speaker * 4;
            info[at..at + 2].copy_from_slice(&azimuth.to_le_bytes());
            info[at + 2..at + 4].copy_from_slice(&elevation.to_le_bytes());
        }
        Ok(if write(args, out, &info) {
            0
        } else {
            INVALID_POINTER
        })
    }

    pub(super) fn array_size(&self, args: &dyn Args) -> Result<u64, RegistryError> {
        let flag = |index| arg(args, index) as u8 != 0;
        Ok(array_bytes(arg(args, 0) as u32, flag(1), flag(2)))
    }

    pub(super) fn array_create(&self, args: &dyn Args) -> Result<u64, RegistryError> {
        let (out, vbap) = (arg(args, 0), arg(args, 1));
        let Some(block) = read(args, vbap, VBAP_BYTES).filter(|_| out != 0) else {
            return Ok(INVALID_POINTER);
        };
        let (positions, speakers) = (u64_at(&block, 0), u32_at(&block, 8));
        let (three_d, memory, size) = (block[0xc] != 0, u64_at(&block, 0x10), u64_at(&block, 0x18));
        let fits = size >= array_bytes(speakers, three_d, arg(args, 2) != 0);
        if !(1..=SPEAKERS_MAX).contains(&speakers) || memory == 0 || !fits {
            return Ok(INVALID_PARAM);
        }
        if read(args, positions, speakers as usize * POSITION_BYTES).is_none() {
            return Ok(INVALID_PARAM);
        }
        if !write(args, out, &memory.to_le_bytes()) {
            return Ok(INVALID_POINTER);
        }
        let mut state = self.lock("sceAudioOut2SpeakerArrayCreate")?;
        if !state.arrays.contains(&memory) {
            state.arrays.push(memory);
        }
        Ok(0)
    }

    pub(super) fn array_destroy(&self, args: &dyn Args) -> Result<u64, RegistryError> {
        let handle = arg(args, 0);
        let mut state = self.lock("sceAudioOut2SpeakerArrayDestroy")?;
        state.arrays.retain(|array| *array != handle);
        Ok(0)
    }

    pub(super) fn latency(&self, args: &dyn Args) -> Result<u64, RegistryError> {
        let (user, output, micros) = (arg(args, 0) as u32, arg(args, 1) as u32, arg(args, 2));
        if output > OUTPUT_LAST {
            return Ok(INVALID_PARAM);
        }
        let mut state = self.lock("sceAudioOut2Set3DLatency")?;
        let table = &mut state.latencies;
        if let Some(entry) = table
            .iter_mut()
            .find(|(u, o, _)| *u == user && *o == output)
        {
            entry.2 = micros as u32;
        } else if table.len() == LATENCIES_MAX {
            return Ok(PORT_FULL);
        } else {
            table.push((user, output, micros as u32));
        }
        Ok(0)
    }
}
