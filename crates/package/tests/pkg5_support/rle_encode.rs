//! The RLE encoder grounded in `formats::kraken::rle.rs`: literals grow from the front of the
//! body while commands are consumed from the back. The shared form (`body[0] == 0`) keeps
//! literals and commands in one region; the nested form frames the literals as one raw array
//! (`body[0] != 0`), which the decoder expands before its command walk.
//!
//! Commands, in emission order: `0x01` takes the fill byte from the next literal; the two-byte
//! `0x09..0x0F` form fills `128 * n` bytes with no literals (capped at 1792 chunks so the
//! command byte never reaches `0x10`); the two-byte `0x10..0x2F` form copies `value & 0x3F`
//! literals and fills `value >> 6` bytes, used here with zero copies for fills of 1..63.

/// Builds the literals (one per run) and the reversed command bytes for `plaintext`.
fn encode_runs(plaintext: &[u8]) -> (Vec<u8>, Vec<u8>) {
    let mut literals = Vec::new();
    let mut emission = Vec::new();
    let mut index = 0;
    while index < plaintext.len() {
        let byte = plaintext[index];
        let mut count = 1;
        while index + count < plaintext.len() && plaintext[index + count] == byte {
            count += 1;
        }
        index += count;
        literals.push(byte);
        emission.push(0x01);
        while count >= 128 {
            let chunks = (count / 128).min(1792);
            emission.push((0x09 + ((chunks - 1) >> 8)) as u8);
            emission.push(((chunks - 1) & 0xFF) as u8);
            count -= chunks * 128;
        }
        while count > 0 {
            let take = count.min(63);
            let value = 0x1000 + take * 64;
            emission.push((value >> 8) as u8);
            emission.push((value & 0xFF) as u8);
            count -= take;
        }
    }
    (literals, emission.into_iter().rev().collect())
}

/// The shared form: one region holds the literals at the front and the commands at the back.
pub fn shared(plaintext: &[u8]) -> Vec<u8> {
    let (literals, commands) = encode_runs(plaintext);
    let mut body = vec![0u8];
    body.extend(literals);
    body.extend(commands);
    body
}

/// The nested form: the raw-array header (2-byte short form below 4096 literals, the 3-byte
/// form beyond) prefixes the literals; the commands follow the array's consumed bytes.
pub fn nested(plaintext: &[u8]) -> Vec<u8> {
    let (literals, commands) = encode_runs(plaintext);
    let mut body = if literals.len() < 0x1000 {
        vec![0x80 | (literals.len() >> 8) as u8, literals.len() as u8]
    } else {
        vec![
            (literals.len() >> 16) as u8,
            (literals.len() >> 8) as u8,
            literals.len() as u8,
        ]
    };
    body.extend(literals);
    body.extend(commands);
    body
}
