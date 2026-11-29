//! tANS entropy decoding with five interleaved states and bitstreams consumed from both ends.

use super::bits::{BitReader, shl, shr};
use super::tans_lut::{self, Entry};
use super::tans_table;
use super::{R, Status};

/// Decodes one tANS body into exactly `output`.
pub fn decode(body: &[u8], output: &mut [u8]) -> R<()> {
    if body.len() < 8 || output.len() < 5 {
        return Err(Status::Malformed);
    }
    let mut header = BitReader::forward(body, 0, body.len());
    if header.read_bit_no_refill() != 0 {
        return Err(Status::Malformed);
    }
    let l_bits = header.read_bits_no_refill(2) + 8;
    let table = tans_table::read(&mut header, l_bits).ok_or(Status::Malformed)?;
    let lut = tans_lut::build(&table, l_bits).ok_or(Status::Malformed)?;
    let adjust = (24 - header.bit_pos) / 8;
    let start = (header.p as i64 - i64::from(adjust)) as usize;
    let end = body.len();
    if start >= end || end - start < 5 {
        return Err(Status::Malformed);
    }
    let mask = (1 << l_bits) - 1;
    let mut front_bits = le32(body, start);
    let mut back_bits = be32(body, end - 4);
    let (mut front_pos, mut back_pos) = (32i32, 32i32);
    let mut states = [0u32; 5];
    states[0] = front_bits & mask;
    states[1] = back_bits & mask;
    front_bits = shr(front_bits, i64::from(l_bits));
    back_bits = shr(back_bits, i64::from(l_bits));
    front_pos -= l_bits as i32;
    back_pos -= l_bits as i32;
    states[2] = front_bits & mask;
    states[3] = back_bits & mask;
    front_bits = shr(front_bits, i64::from(l_bits));
    back_bits = shr(back_bits, i64::from(l_bits));
    front_pos -= l_bits as i32;
    back_pos -= l_bits as i32;
    front_bits |= shl(le32(body, start + 4), i64::from(front_pos));
    let mut front = start as i64 + 4 + i64::from((31 - front_pos) >> 3);
    front_pos |= 24;
    states[4] = front_bits & mask;
    front_bits = shr(front_bits, i64::from(l_bits));
    front_pos -= l_bits as i32;
    front -= i64::from(front_pos >> 3);
    front_pos &= 7;
    let back = end as i64 - 4 + i64::from(back_pos >> 3);
    back_pos &= 7;
    run(
        body,
        output,
        &lut,
        &mut states,
        Stream {
            at: front,
            bits: front_bits,
            pos: front_pos,
            backward: false,
        },
        Stream {
            at: back,
            bits: back_bits,
            pos: back_pos,
            backward: true,
        },
    )
}

#[derive(Clone, Copy)]
struct Stream {
    at: i64,
    bits: u32,
    pos: i32,
    backward: bool,
}

impl Stream {
    fn refill(&mut self, body: &[u8]) {
        let word = if self.backward {
            be32(body, self.at.saturating_sub(4) as usize)
        } else {
            le32(body, self.at.max(0) as usize)
        };
        self.bits |= shl(word, i64::from(self.pos));
        let bytes = i64::from((31 - self.pos) >> 3);
        if self.backward {
            self.at -= bytes;
        } else {
            self.at += bytes;
        }
        self.pos |= 24;
    }
}

fn run(
    body: &[u8],
    output: &mut [u8],
    lut: &[Entry],
    states: &mut [u32; 5],
    mut front: Stream,
    mut back: Stream,
) -> R<()> {
    if front.at > back.at {
        return Err(Status::Malformed);
    }
    let target = output.len() - 5;
    let groups: [&[usize]; 3] = [&[0, 1], &[2, 3], &[4]];
    let mut out = 0usize;
    'decode: while out < target {
        for stream in [&mut front, &mut back] {
            for group in groups {
                stream.refill(body);
                for &state in group {
                    let entry = *lut.get(states[state] as usize).ok_or(Status::Malformed)?;
                    output[out] = entry.symbol;
                    out += 1;
                    stream.pos -= i32::from(entry.bits);
                    states[state] = (stream.bits & entry.mask) + u32::from(entry.base);
                    stream.bits = shr(stream.bits, i64::from(entry.bits));
                    if out == target {
                        break 'decode;
                    }
                }
            }
        }
    }
    if back.at - front.at + i64::from(front.pos >> 3) + i64::from(back.pos >> 3) != 0
        || states.iter().fold(0, |all, state| all | state) & !0xFF != 0
    {
        return Err(Status::Malformed);
    }
    for (slot, state) in output[target..].iter_mut().zip(states.iter()) {
        *slot = *state as u8;
    }
    Ok(())
}

fn le32(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(std::array::from_fn(|index| {
        bytes.get(at + index).copied().unwrap_or(0)
    }))
}

fn be32(bytes: &[u8], at: usize) -> u32 {
    u32::from_be_bytes(std::array::from_fn(|index| {
        bytes.get(at + index).copied().unwrap_or(0)
    }))
}
