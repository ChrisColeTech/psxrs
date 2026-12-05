//! Codec instances: `InstanceCreate` checks the context, the flags and the codec, and makes
//! the instance's decoder; its id is the codec above a 14-bit slot.
//!
//! reference-matched: rps5e `ps5hle/audio/ajm/mod.rs` (`instance_flags_valid`: an encoding
//! above 2, bit 13 without bit 10, or a reserved bit is INVALID_FLAGS; 0 channels is 2).

use super::mp3::Mp3;
use super::opus::Opus;
use super::stream::{Encoding, StreamDecoder};
use super::{
    Ajm, DECODED, INVALID_CONTEXT, INVALID_FLAGS, INVALID_PARAMETER, MP3, arg, codec_name,
};
use crate::{Args, RegistryError};

const SLOT_BITS: u32 = 14;
const SLOT_MASK: u32 = (1 << SLOT_BITS) - 1;

pub(super) struct Instance {
    pub context: u32,
    pub decoder: Box<dyn StreamDecoder>,
}

fn flags_valid(flags: u64) -> bool {
    flags & 0x380 < 0x180 && flags & 0x2400 != 0x2000 && flags & 0xf000_0000_ffff_c000 == 0
}

impl Ajm {
    /// `InstanceCreate(context, codec, flags, *instance)`.
    pub(super) fn instance_create(&self, args: &dyn Args) -> Result<u64, RegistryError> {
        const NAME: &str = "sceAjmInstanceCreate";
        let (context, codec) = (arg(args, 0) as u32, arg(args, 1) as u32);
        let (flags, out) = (arg(args, 2), arg(args, 3));
        let mut state = self.lock(NAME)?;
        if out == 0 {
            return Ok(INVALID_PARAMETER);
        }
        if !state.contexts.contains(&context) {
            return Ok(INVALID_CONTEXT);
        }
        let Some(encoding) = Encoding::of_flags(flags).filter(|_| flags_valid(flags)) else {
            return Ok(INVALID_FLAGS);
        };
        let Some(name) = codec_name(codec) else {
            return Ok(INVALID_PARAMETER);
        };
        if !DECODED.contains(&codec) {
            let detail = format!("codec {codec} ({name}): psxrs has no decoder for it");
            return Err(RegistryError::new("Unimplemented", NAME, detail));
        }
        let channels = match (flags & 0x7f) as u32 {
            0 => 2,
            limit => limit,
        };
        let host = std::sync::Arc::clone(&self.host);
        let decoder: Box<dyn StreamDecoder> = if codec == MP3 {
            Box::new(Mp3::new(host, encoding))
        } else {
            Box::new(Opus::new(host, channels, encoding))
        };
        let mut slot = state.next_slot;
        let id = loop {
            slot = (slot + 1) & SLOT_MASK;
            let id = codec << SLOT_BITS | slot;
            if slot != 0 && !state.instances.contains_key(&id) {
                break id;
            }
            if slot == state.next_slot {
                return Ok(INVALID_PARAMETER);
            }
        };
        if args.write_memory(out, &id.to_le_bytes()).is_err() {
            return Ok(INVALID_PARAMETER);
        }
        state.next_slot = slot;
        state.instances.insert(id, Instance { context, decoder });
        Ok(0)
    }

    /// `InstanceDestroy(context, instance)`: an instance that is not there is already gone.
    pub(super) fn instance_destroy(&self, args: &dyn Args) -> Result<u64, RegistryError> {
        let (context, instance) = (arg(args, 0) as u32, arg(args, 1) as u32);
        let mut state = self.lock("sceAjmInstanceDestroy")?;
        if !state.contexts.contains(&context) {
            return Ok(INVALID_CONTEXT);
        }
        state.instances.remove(&instance);
        Ok(0)
    }
}
