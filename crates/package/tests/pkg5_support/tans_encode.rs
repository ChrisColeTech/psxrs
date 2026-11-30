//! The inverse tANS encoder for the two-symbol L=8 sparse table that `formats::kraken::tans`
//! reads. Every byte is grounded in the real decoder: the header is the exact bit stream
//! `tans_table::read` parses for 'a' listed at weight 128 and 'b' taking the remaining 128, and
//! the state mechanics follow `tans_lut::build`'s placement for that table — state `s` decodes
//! to 'a' exactly when `(s & 63) < 32`, and each step consumes one stream bit into the next
//! state `2 * (s & 31) + bit`.
//!
//! Body layout: `body[start..start + 3]` seeds states 0, 2, 4 (the front reader consumes bytes
//! ascending, least-significant first); `body[end - 2..end]` seeds states 3 and 1 (the back
//! reader consumes descending); the front stream's step bits pack least-significant-first into
//! bytes ascending from `body[start + 3]`, the back stream's into bytes descending from
//! `body[end - 3]`. Decode steps visit slots 0..4 five times through the front stream and then
//! five through the back, so a step's stream is `front` while `step % 10 < 5`. The final five
//! output bytes are the final states, which this table caps below 64; seeds may be any state.

const TABLE_HEADER: [u8; 5] = [0x01, 0x0C, 0x30, 0x0C, 0x40];

fn symbol_at(state: u32) -> u8 {
    if (state & 63) < 32 { b'a' } else { b'b' }
}

fn pack_lsb(bits: &[u32]) -> Vec<u8> {
    let mut out = vec![0u8; bits.len().div_ceil(8)];
    for (index, &bit) in bits.iter().enumerate() {
        out[index / 8] |= ((bit & 1) as u8) << (index % 8);
    }
    out
}

/// Encodes `plaintext` — whose decoded prefix (all but the last five bytes) holds only 'a' and
/// 'b' and whose last five bytes (the final states) stay below 64 — into one tANS body that
/// `tans::decode` must return byte-for-byte.
pub fn tans_two_symbol(plaintext: &[u8]) -> Vec<u8> {
    assert!(
        plaintext.len() >= 5,
        "tANS output holds at least the five states"
    );
    let steps = plaintext.len() - 5;
    assert!(
        plaintext[..steps]
            .iter()
            .all(|&byte| byte == b'a' || byte == b'b'),
        "the two-symbol table only holds 'a' and 'b'"
    );
    assert!(
        plaintext[plaintext.len() - 5..]
            .iter()
            .all(|&byte| byte < 64),
        "the final states are the last five bytes, capped below 64"
    );
    let steps = plaintext.len() - 5;
    let mut seeds = [0u32; 5];
    let mut step_bits = vec![0u32; steps];
    for slot in 0..5 {
        let mut after = u32::from(plaintext[plaintext.len() - 5 + slot]);
        let taken: Vec<usize> = (slot..steps).step_by(5).collect();
        for &step in taken.iter().rev() {
            assert!(after < 64, "the next state stays inside the table");
            let wanted = plaintext[step];
            let base = after >> 1;
            let lane = if wanted == b'a' { 0 } else { 1 };
            let before = 32 * lane + base;
            assert_eq!(symbol_at(before), wanted, "the walk must reach the symbol");
            step_bits[step] = after & 1;
            after = before;
        }
        seeds[slot] = after;
    }
    let front: Vec<u32> = (0..steps)
        .filter(|&step| step % 10 < 5)
        .map(|step| step_bits[step])
        .collect();
    let back: Vec<u32> = (0..steps)
        .filter(|&step| step % 10 >= 5)
        .map(|step| step_bits[step])
        .collect();
    let mut body = TABLE_HEADER.to_vec();
    body.push(seeds[0] as u8);
    body.push(seeds[2] as u8);
    body.push(seeds[4] as u8);
    body.extend(pack_lsb(&front));
    let mut back_bytes = pack_lsb(&back);
    back_bytes.reverse();
    body.extend(back_bytes);
    body.push(seeds[3] as u8);
    body.push(seeds[1] as u8);
    body
}
