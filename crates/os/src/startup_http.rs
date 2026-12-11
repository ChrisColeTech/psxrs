//! libSceHttp's setup calls: a context over a libSceNet pool and a libSceSsl context,
//! templates on a context, connections on a template. All of it works offline: these calls
//! only make and remove objects.
//!
//! reference-matched: rps5e `ps5hle/src/http.rs:321-339` (init: a pool of no bytes is
//! `INVALID_VALUE`, a pool or SSL context that does not exist `OUT_OF_MEMORY`), `:342-362`
//! (term), `:365-389` (templates; an unknown context is `OUT_OF_MEMORY`), `:392-438`
//! (connections: null server or scheme `INVALID_VALUE`, a null or empty URL `INVALID_URL`,
//! a dead template `OUT_OF_MEMORY`).

mod uri;

use std::sync::Arc;

use crate::http_objects::{
    FAULT, INVALID_ID, INVALID_URL, INVALID_VALUE, Kind, OUT_OF_MEMORY, Shared, lock,
};
use crate::startup_files::read_path;
use crate::{Args, Registry, RegistryError, Value};

const LIB: &str = "libSceHttp";

pub(crate) fn register(
    registry: &mut Registry,
    pools: crate::startup_net_pool::Shared,
    ssl: crate::startup_ssl::Shared,
) -> Result<Shared, RegistryError> {
    uri::register(registry)?;
    let http = Shared::default();
    let shared = Arc::clone(&http);
    registry.register_with_arity(
        LIB,
        "A9cVMUtEp4Y",
        "sceHttpInit",
        3,
        Arc::new(move |args| {
            let pool = args.integer(0).unwrap_or(0);
            let ssl_context = args.integer(1).unwrap_or(0);
            if args.integer(2).unwrap_or(0) == 0 {
                return Ok(Value::Integer(INVALID_VALUE));
            }
            let ssl_lives = crate::startup_ssl::lock(&ssl).lives(ssl_context);
            if !ssl_lives || !crate::startup_net_pool::lives(&pools, pool) {
                return Ok(Value::Integer(OUT_OF_MEMORY));
            }
            Ok(Value::Integer(lock(&shared).create(Kind::Context)))
        }),
    )?;
    for (nid, name, kind) in [
        ("Ik-KpLTlf7Q", "sceHttpTerm", Kind::Context),
        ("4I8vEpuEhZ8", "sceHttpDeleteTemplate", Kind::Template),
        ("P6A3ytpsiYc", "sceHttpDeleteConnection", Kind::Connection),
        ("qe7oZ+v4PWA", "sceHttpDeleteRequest", Kind::Request),
    ] {
        let shared = Arc::clone(&http);
        registry.register_with_arity(
            LIB,
            nid,
            name,
            1,
            Arc::new(move |args| {
                let id = args.integer(0).unwrap_or(0);
                Ok(Value::Integer(lock(&shared).delete(kind, id)))
            }),
        )?;
    }
    let shared = Arc::clone(&http);
    registry.register_with_arity(
        LIB,
        "0gYjPTR-6cY",
        "sceHttpCreateTemplate",
        4,
        Arc::new(move |args| {
            let context = args.integer(0).unwrap_or(0);
            Ok(Value::Integer(child(&shared, Kind::Template, context)))
        }),
    )?;
    let shared = Arc::clone(&http);
    registry.register_with_arity(
        LIB,
        "Kiwv9r4IZCc",
        "sceHttpCreateConnection",
        5,
        Arc::new(move |args| {
            let template = args.integer(0).unwrap_or(0);
            let server = args.integer(1).unwrap_or(0);
            let scheme = args.integer(2).unwrap_or(0);
            if server == 0 || scheme == 0 {
                return Ok(Value::Integer(INVALID_VALUE));
            }
            if text(args, server).is_none() || text(args, scheme).is_none() {
                return Ok(Value::Integer(FAULT));
            }
            Ok(Value::Integer(child(&shared, Kind::Connection, template)))
        }),
    )?;
    let shared = Arc::clone(&http);
    registry.register_with_arity(
        LIB,
        "qgxDBjorUxs",
        "sceHttpCreateConnectionWithURL",
        3,
        Arc::new(move |args| {
            let template = args.integer(0).unwrap_or(0);
            let url = text(args, args.integer(1).unwrap_or(0));
            if url.is_none_or(|url| url.is_empty()) {
                return Ok(Value::Integer(INVALID_URL));
            }
            Ok(Value::Integer(child(&shared, Kind::Connection, template)))
        }),
    )?;
    // A template's or connection's settings: a live object is checked and the value is not
    // kept (nothing here reads it back). reference-matched: shadPS4 `network/http.cpp`
    // (these answer ORBIS_OK).
    for (nid, name) in [
        ("0S9tTH0uqTU", "sceHttpSetConnectTimeOut"),
        ("xegFfZKBVlw", "sceHttpSetSendTimeOut"),
        ("yigr4V0-HTM", "sceHttpSetRecvTimeOut"),
        ("PDxS48xGQLs", "sceHttpSetChunkedTransferEnabled"),
    ] {
        let shared = Arc::clone(&http);
        registry.register_with_arity(
            LIB,
            nid,
            name,
            2,
            Arc::new(move |args| {
                let id = args.integer(0).unwrap_or(0);
                if lock(&shared).any(id).is_none() {
                    return Ok(Value::Integer(INVALID_ID));
                }
                Ok(Value::Integer(0))
            }),
        )?;
    }
    registry.register_with_arity(
        LIB,
        "DK+GoXCNT04",
        "sceHttpsLoadCert",
        3,
        Arc::new(|_args| Ok(Value::Integer(0))),
    )?;
    Ok(http)
}

/// A new object of `kind` under the live `parent`: a template on a context, a connection
/// on a template, a request on a connection. A parent that does not exist is
/// `OUT_OF_MEMORY` (a context has no parent and is not made here).
pub(crate) fn child(http: &Shared, kind: Kind, parent: u64) -> u64 {
    let parent_kind = match kind {
        Kind::Context | Kind::Template => Kind::Context,
        Kind::Connection => Kind::Template,
        Kind::Request => Kind::Connection,
    };
    let mut http = lock(http);
    if kind == Kind::Context || http.object(parent_kind, parent).is_none() {
        return OUT_OF_MEMORY;
    }
    http.create(kind)
}

/// The guest string at `address`; none for a null or unreadable address.
pub(crate) fn text(args: &dyn Args, address: u64) -> Option<String> {
    if address == 0 {
        return None;
    }
    read_path(args, address, "libSceHttp").ok()
}
