//! libSceHttp's requests on a console that is offline: a request is made on a connection,
//! sending it times out, and the response calls report that result with cleared outputs.
//!
//! reference-matched: rps5e `ps5hle/src/http.rs:440-476` (eight methods by number, an
//! unknown one `UNKNOWN_METHOD`; a null URL `INVALID_VALUE`; an empty URL or a dead
//! connection `OUT_OF_MEMORY`), `:835-846` (a send times out), `:873-887` (status code),
//! `:909-934` (content length: the result word is -1 without a response; read data).

use std::sync::Arc;

use crate::http_objects::{FAULT, INVALID_ID, INVALID_VALUE, OUT_OF_MEMORY, UNKNOWN_METHOD};
use crate::http_objects::{Kind, Shared, lock};
use crate::startup_http::{child, text};
use crate::{Registry, RegistryError, Value};

const LIB: &str = "libSceHttp";
/// GET, POST, HEAD, OPTIONS, PUT, DELETE, TRACE, CONNECT.
const METHODS: u64 = 8;
/// The content-length result word when there is no response.
const NO_LENGTH: u32 = u32::MAX;

pub(crate) fn register(registry: &mut Registry, http: Shared) -> Result<(), RegistryError> {
    let shared = Arc::clone(&http);
    registry.register_with_arity(
        LIB,
        "Aeu5wVKkF9w",
        "sceHttpCreateRequestWithURL",
        4,
        Arc::new(move |args| {
            let connection = args.integer(0).unwrap_or(0);
            if args.integer(1).unwrap_or(0) as u32 as u64 >= METHODS {
                return Ok(Value::Integer(UNKNOWN_METHOD));
            }
            let Some(url) = text(args, args.integer(2).unwrap_or(0)) else {
                return Ok(Value::Integer(INVALID_VALUE));
            };
            if url.is_empty() {
                return Ok(Value::Integer(OUT_OF_MEMORY));
            }
            Ok(Value::Integer(child(&shared, Kind::Request, connection)))
        }),
    )?;
    let shared = Arc::clone(&http);
    registry.register_with_arity(
        LIB,
        "1e2BNwI-XzE",
        "sceHttpSendRequest",
        3,
        Arc::new(move |args| {
            let id = args.integer(0).unwrap_or(0);
            let mut http = lock(&shared);
            let Some(request) = http.object(Kind::Request, id) else {
                return Ok(Value::Integer(INVALID_ID));
            };
            request.sent = true;
            Ok(Value::Integer(request.result()))
        }),
    )?;
    let shared = Arc::clone(&http);
    registry.register_with_arity(
        LIB,
        "0a2TBNfE3BU",
        "sceHttpGetStatusCode",
        2,
        Arc::new(move |args| {
            let output = args.integer(1).unwrap_or(0);
            if output == 0 {
                return Ok(Value::Integer(INVALID_VALUE));
            }
            if args.write_memory(output, &0u32.to_le_bytes()).is_err() {
                return Ok(Value::Integer(FAULT));
            }
            Ok(Value::Integer(result(
                &shared,
                args.integer(0).unwrap_or(0),
            )))
        }),
    )?;
    let shared = Arc::clone(&http);
    registry.register_with_arity(
        LIB,
        "yuO2H2Uvnos",
        "sceHttpGetResponseContentLength",
        3,
        Arc::new(move |args| {
            let word = args.integer(1).unwrap_or(0);
            let length = args.integer(2).unwrap_or(0);
            if word == 0 || length == 0 {
                return Ok(Value::Integer(INVALID_VALUE));
            }
            let cleared = args.write_memory(word, &0u32.to_le_bytes()).is_ok()
                && args.write_memory(length, &0u64.to_le_bytes()).is_ok();
            if !cleared {
                return Ok(Value::Integer(FAULT));
            }
            let answer = result(&shared, args.integer(0).unwrap_or(0));
            if answer != INVALID_ID {
                args.write_memory(word, &NO_LENGTH.to_le_bytes())?;
            }
            Ok(Value::Integer(answer))
        }),
    )?;
    let shared = Arc::clone(&http);
    registry.register_with_arity(
        LIB,
        "EY28T2bkN7k",
        "sceHttpAddRequestHeader",
        4,
        Arc::new(move |args| {
            let id = args.integer(0).unwrap_or(0);
            if lock(&shared).object(Kind::Request, id).is_none() {
                return Ok(Value::Integer(INVALID_ID));
            }
            if text(args, args.integer(1).unwrap_or(0)).is_none()
                || text(args, args.integer(2).unwrap_or(0)).is_none()
            {
                return Ok(Value::Integer(FAULT));
            }
            Ok(Value::Integer(0))
        }),
    )?;
    let shared = Arc::clone(&http);
    registry.register_with_arity(
        LIB,
        "aCYPMSUIaP8",
        "sceHttpGetAllResponseHeaders",
        3,
        Arc::new(move |args| {
            let cleared = |address: u64| {
                address == 0 || args.write_memory(address, &0u64.to_le_bytes()).is_ok()
            };
            if !cleared(args.integer(1).unwrap_or(0)) || !cleared(args.integer(2).unwrap_or(0)) {
                return Ok(Value::Integer(FAULT));
            }
            Ok(Value::Integer(result(
                &shared,
                args.integer(0).unwrap_or(0),
            )))
        }),
    )?;
    registry.register_with_arity(
        LIB,
        "P5pdoykPYTk",
        "sceHttpReadData",
        3,
        Arc::new(move |args| {
            let data = args.integer(1).unwrap_or(0);
            let size = args.integer(2).unwrap_or(0);
            if data == 0 && size != 0 {
                return Ok(Value::Integer(INVALID_VALUE));
            }
            Ok(Value::Integer(result(&http, args.integer(0).unwrap_or(0))))
        }),
    )
}

/// What a response call answers for request `id`: there is never a response, so it is why.
fn result(http: &Shared, id: u64) -> u64 {
    match lock(http).object(Kind::Request, id) {
        Some(request) => request.result(),
        None => INVALID_ID,
    }
}
