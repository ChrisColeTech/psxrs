//! Entropy-array framing (docs/02 section 2.10): the header forms `formats::kraken::entropy`'s
//! `decode_sizes` reads, so constructed fixtures carry only bytes the real decoder accepts.

/// The 5-byte long header: the codec in byte 0's top nibble, output - 1 across byte 0's low
/// nibble and the big-endian word's top 14 bits, body length in the word's low 18 bits. The
/// body must be strictly shorter than the output.
pub fn framed(codec: u32, body: &[u8], output: usize) -> Vec<u8> {
    assert!(body.len() < output, "the long form declares compression");
    assert!(output <= 0x4_0000, "the long form holds 22-bit sizes");
    assert!(body.len() <= 0x3_FFFF, "the long form holds an 18-bit body");
    let size = (output - 1) as u32;
    let bits = ((size & 0x3_FFFF) << 18) | body.len() as u32;
    let mut out = vec![((codec << 4) | (size >> 14)) as u8];
    out.extend_from_slice(&bits.to_be_bytes());
    out.extend_from_slice(body);
    out
}

/// The 3-byte short header: output = body length + the middle 10 bits + 1, so the body may
/// reach 1023 bytes and the output 2047.
pub fn framed_short(codec: u8, body: &[u8], output_extra: usize) -> Vec<u8> {
    assert!(body.len() <= 0x3FF, "the short form holds a 10-bit body");
    assert!(
        output_extra <= 0x3FF,
        "the short form holds a 10-bit excess"
    );
    let bits = ((0x80 | (u32::from(codec) << 4)) << 16)
        | ((output_extra as u32) << 10)
        | body.len() as u32;
    let mut out = vec![(bits >> 16) as u8, (bits >> 8) as u8, bits as u8];
    out.extend_from_slice(body);
    out
}

/// Frames `body` in the short form so it decodes to exactly `output` bytes.
pub fn framed_short_output(codec: u8, body: &[u8], output: usize) -> Vec<u8> {
    assert!(body.len() < output, "the short form declares expansion");
    framed_short(codec, body, output - body.len() - 1)
}
