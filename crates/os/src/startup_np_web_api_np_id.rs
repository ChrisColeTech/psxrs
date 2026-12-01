//! `sceNpWebApiUtilityParseNpId`: an NP id as the Web API's JSON carries it (base64 of
//! `handle@option`) into the 36-byte `SceNpId`. It reads no account and no network.
//!
//! reference-matched: AnyPS5 `core/libs/prx/libSceNpWebApi/ParseNpId.cpp:95-128` (decoding
//! ends at the first `=`, characters outside the alphabet are passed over; the handle is
//! what precedes `@`, at most 16 bytes; the option is what follows it without `/` and `.`,
//! at most 8 bytes; the first reserved byte is 1; a null output is allowed; an unreadable
//! text or unwritable output is libSceNp's `INVALID_ARGUMENT`).

use std::sync::Arc;

use crate::startup_http::text;
use crate::startup_np_web_api::LIB;
use crate::{Registry, RegistryError, Value};

const NP_INVALID_ARGUMENT: u64 = 0x8055_0003;
/// `SceNpId`: a 16-byte handle with its terminator and padding (20), 8 option bytes, 8
/// reserved.
const NP_ID_BYTES: usize = 36;
const HANDLE_BYTES: usize = 16;
const OPTION_AT: usize = 20;
const OPTION_BYTES: usize = 8;
const RESERVED_AT: usize = 28;

pub(crate) fn register(registry: &mut Registry) -> Result<(), RegistryError> {
    registry.register_with_arity(
        LIB,
        "or0e885BlXo",
        "sceNpWebApiUtilityParseNpId",
        2,
        Arc::new(|args| {
            let Some(encoded) = text(args, args.integer(0).unwrap_or(0)) else {
                return Ok(Value::Integer(NP_INVALID_ARGUMENT));
            };
            let output = args.integer(1).unwrap_or(0);
            let written = output == 0 || args.write_memory(output, &np_id(&encoded)).is_ok();
            let code = if written { 0 } else { NP_INVALID_ARGUMENT };
            Ok(Value::Integer(code))
        }),
    )
}

fn np_id(encoded: &str) -> [u8; NP_ID_BYTES] {
    let decoded = decode(encoded);
    let mut parts = decoded.splitn(2, |byte| *byte == b'@');
    let handle = parts.next().unwrap_or_default();
    let option = parts.next().unwrap_or_default();
    let mut id = [0u8; NP_ID_BYTES];
    for (to, from) in id[..HANDLE_BYTES].iter_mut().zip(handle) {
        *to = *from;
    }
    let option = option.iter().filter(|byte| !matches!(byte, b'/' | b'.'));
    for (to, from) in id[OPTION_AT..OPTION_AT + OPTION_BYTES]
        .iter_mut()
        .zip(option)
    {
        *to = *from;
    }
    id[RESERVED_AT] = 1;
    id
}

/// Standard base64 up to the first `=`; a character outside the alphabet is passed over.
fn decode(encoded: &str) -> Vec<u8> {
    let mut decoded = Vec::new();
    let (mut bits, mut count) = (0u32, 0u32);
    for byte in encoded.bytes().take_while(|byte| *byte != b'=') {
        let value = match byte {
            b'A'..=b'Z' => byte - b'A',
            b'a'..=b'z' => byte - b'a' + 26,
            b'0'..=b'9' => byte - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => continue,
        };
        bits = (bits << 6 | u32::from(value)) & 0xffff;
        count += 6;
        if count >= 8 {
            count -= 8;
            decoded.push((bits >> count) as u8);
        }
    }
    decoded
}
