//! PM4, the GPU's command stream: a run of 32-bit words holding packets. A packet's first word
//! is its header; bits 30-31 give the type. Type 0 writes consecutive registers (bits 0-15 the
//! first register, bits 16-29 the value count minus one); a zero header names no register and no
//! value, so it takes one word (GNM's compute streams carry it between states). Type 2 is a
//! one-word filler. Type 3 is an operation (bits 8-15 the opcode, bits 16-29 the body's word count
//! minus one, bit 0 predicated, bit 1 compute rather than graphics). Type 1 is not used.
//! The four register-set operations carry a register offset and values; each kind of register
//! has its own base: config 0x2000, shader 0x2C00, context 0xA000, user config 0xC000.
//! reference-matched: shadPS4Plus `video_core/amdgpu/pm4_cmds.h:27-62` (header fields),
//! `pm4_opcodes.h` (the opcode numbers in `data/pm4_opcodes.tsv`; 0x82, 0x87, 0x89 and 0x8a
//! are Southern Islands', from Linux's `sid.h`, and not in Sea Islands' `cikd.h`: they are
//! there to be named, not run); the register bases are the AMD driver's
//! `PACKET3_SET_*_REG_START` values (`sid.h`), in words.

use crate::model::Error;

/// The opcode numbers and names, one `number<TAB>name` row each.
const OPCODES: &str = include_str!("../../data/pm4_opcodes.tsv");

pub const SET_CONFIG_REGISTER: u8 = 0x68;
pub const SET_CONTEXT_REGISTER: u8 = 0x69;
pub const SET_SHADER_REGISTER: u8 = 0x76;
pub const SET_USER_CONFIG_REGISTER: u8 = 0x79;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Packet<'a> {
    /// Values for consecutive registers from `register`.
    Registers {
        register: u32,
        values: &'a [u32],
    },
    Filler,
    Operation {
        opcode: u8,
        predicated: bool,
        compute: bool,
        body: &'a [u32],
    },
}

impl Packet<'_> {
    /// How many words the packet takes, its header included.
    pub fn size(&self) -> usize {
        1 + match self {
            Self::Registers { values, .. } => values.len(),
            Self::Filler => 0,
            Self::Operation { body, .. } => body.len(),
        }
    }
}

/// The packets of a command buffer in order, each with the word offset of its header. The
/// first malformed packet ends the walk with an error that names its offset.
pub fn packets(words: &[u32]) -> Packets<'_> {
    Packets { words, at: 0 }
}

pub struct Packets<'a> {
    words: &'a [u32],
    at: usize,
}

impl<'a> Iterator for Packets<'a> {
    type Item = Result<(usize, Packet<'a>), Error>;

    fn next(&mut self) -> Option<Self::Item> {
        let offset = self.at;
        let header = *self.words.get(offset)?;
        let count = ((header >> 16) & 0x3fff) as usize + 1;
        let body = |words: &'a [u32]| {
            words.get(offset + 1..offset + 1 + count).ok_or_else(|| {
                let have = words.len() - offset - 1;
                Error::command(
                    offset,
                    format!("the packet needs {count} words, {have} follow"),
                )
            })
        };
        let packet = match header >> 30 {
            // A zero header is a one-word packet: its register and value count are both zero, so
            // it names nothing to write and the walk stays on the next word. GNM's compute
            // streams carry it between states.
            0 if header == 0 => {
                self.at += 1;
                return Some(Ok((offset, Packet::Filler)));
            }
            0 => body(self.words).map(|values| Packet::Registers {
                register: header & 0xffff,
                values,
            }),
            2 => {
                self.at += 1;
                return Some(Ok((offset, Packet::Filler)));
            }
            3 => body(self.words).map(|body| Packet::Operation {
                opcode: (header >> 8) as u8,
                predicated: header & 1 != 0,
                compute: header & 2 != 0,
                body,
            }),
            _ => Err(Error::command(
                offset,
                format!("header {header:#010x} is a type 1 packet"),
            )),
        };
        // a malformed packet ends the walk
        self.at = match &packet {
            Ok(_) => offset + 1 + count,
            Err(_) => self.words.len(),
        };
        Some(packet.map(|packet| (offset, packet)))
    }
}

/// A command buffer's bytes as its words.
pub fn words(bytes: &[u8]) -> Result<Vec<u32>, Error> {
    let (whole, rest) = bytes.as_chunks::<4>();
    if !rest.is_empty() {
        let reason = format!("{} bytes is not a whole number of words", bytes.len());
        return Err(Error::command(whole.len(), reason));
    }
    Ok(whole.iter().map(|word| u32::from_le_bytes(*word)).collect())
}

/// The name of a type-3 opcode, when the table has it.
pub fn opcode_name(opcode: u8) -> Option<&'static str> {
    OPCODES.lines().find_map(|row| {
        let (number, name) = row.split_once('\t')?;
        (number.parse() == Ok(opcode)).then_some(name)
    })
}

/// What a packet is, for a message: its name and number, and the header bits that are set.
pub fn describe(packet: &Packet<'_>) -> String {
    match packet {
        Packet::Registers { register, values } => {
            let count = values.len();
            format!("a type 0 packet ({count} registers from {register:#x})")
        }
        Packet::Filler => "a filler".to_owned(),
        Packet::Operation {
            opcode,
            predicated,
            compute,
            ..
        } => {
            let name = opcode_name(*opcode).unwrap_or("an unknown operation");
            let predicated = if *predicated { ", predicated" } else { "" };
            let compute = if *compute { ", compute" } else { "" };
            format!("{name} ({opcode:#04x}{predicated}{compute})")
        }
    }
}

/// For a register-set operation: the first register it writes (base plus the body's offset
/// word) and the values that follow.
pub fn register_write(opcode: u8, body: &[u32]) -> Option<(u32, &[u32])> {
    let base = match opcode {
        SET_CONFIG_REGISTER => 0x2000,
        SET_SHADER_REGISTER => 0x2c00,
        SET_CONTEXT_REGISTER => 0xa000,
        SET_USER_CONFIG_REGISTER => 0xc000,
        _ => return None,
    };
    let (offset, values) = body.split_first()?;
    Some((base + (offset & 0xffff), values))
}
