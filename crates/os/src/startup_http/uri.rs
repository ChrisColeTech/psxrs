//! `sceHttpUriEscape(char *out, size_t *require, size_t prepare, const char *in)`: percent-
//! encodes every byte outside RFC 3986's unreserved set (letters, digits, `- _ . ~`) as `%XX`
//! with capital hex digits. The size with the terminator goes to `require` when given; the
//! text to `out` when given, which needs that many bytes (`prepare`), else OUT_OF_MEMORY and
//! nothing written. A null input, or neither output, is INVALID_VALUE.
//!
//! reference-matched (both agree): AnyPS5 `libSceHttp/src/Uri.cpp:200-206,287-308`, rps5e
//! `ps5hle/src/http.rs:1099-1139`.

use std::sync::Arc;

use crate::http_objects::{INVALID_VALUE, OUT_OF_MEMORY};
use crate::{Args, Registry, RegistryError, Value};

const HEX: &[u8; 16] = b"0123456789ABCDEF";
/// rps5e's bound on the input (AnyPS5 reads to the terminator).
const INPUT_LIMIT: usize = 1 << 20;
const STEP: usize = 256;

pub(super) fn register(registry: &mut Registry) -> Result<(), RegistryError> {
    registry.register_with_arity(
        super::LIB,
        "YuOW3dDAKYc",
        "sceHttpUriEscape",
        4,
        Arc::new(|args| escape(args).map(Value::Integer)),
    )
}

fn escape(args: &dyn Args) -> Result<u64, RegistryError> {
    let value = |index| args.integer(index).unwrap_or(0);
    let (out, require, prepare, input) = (value(0), value(1), value(2), value(3));
    if input == 0 || (out == 0 && require == 0) {
        return Ok(INVALID_VALUE);
    }
    let Some(text) = read(args, input)? else {
        return Ok(INVALID_VALUE);
    };
    let mut escaped = Vec::with_capacity(text.len() + 1);
    for byte in text {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            escaped.push(byte);
        } else {
            escaped.extend([
                b'%',
                HEX[usize::from(byte >> 4)],
                HEX[usize::from(byte & 15)],
            ]);
        }
    }
    escaped.push(0);
    let needed = escaped.len() as u64;
    if require != 0 {
        args.write_memory(require, &needed.to_le_bytes())?;
    }
    if out == 0 {
        return Ok(0);
    }
    if prepare < needed {
        return Ok(OUT_OF_MEMORY);
    }
    args.write_memory(out, &escaped)?;
    Ok(0)
}

/// The bytes before the terminator; None past the limit.
fn read(args: &dyn Args, address: u64) -> Result<Option<Vec<u8>>, RegistryError> {
    let mut bytes = Vec::new();
    while bytes.len() < INPUT_LIMIT {
        let mut chunk = [0u8; STEP];
        args.read_memory(address + bytes.len() as u64, &mut chunk)?;
        if let Some(end) = chunk.iter().position(|byte| *byte == 0) {
            bytes.extend_from_slice(&chunk[..end]);
            return Ok(Some(bytes));
        }
        bytes.extend_from_slice(&chunk);
    }
    Ok(None)
}
