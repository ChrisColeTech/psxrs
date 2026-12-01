//! libSceNpScore (rankings) and libSceNpWebApi's library contexts, for a user who is signed
//! out. A score title context cannot be made without an account, so none ever exists, and
//! with no context there is no request: every call on one answers that its id names
//! nothing. A Web API library context is an object with an id.
//!
//! reference-matched: AnyPS5 `core/libs/prx/libSceNpScoreRanking/Export.cpp:16-21` (codes),
//! `:346-350` (the `A` create answers `SIGNED_OUT`), `:212-248, 299-303` (abort, create
//! request, delete context, delete request and poll on an id that names nothing:
//! `INVALID_ID`); AnyPS5-ps4 `core/libs/prx/libSceNpWebApi/Export.cpp:9-15, 130-139` (ids 1
//! to 0x7fff handed out in rotation, a full table), `:161-164` (terminate).

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard};

use crate::{Registry, RegistryError, Value};

const SCORE: &str = "libSceNpScore";
const WEB_API: &str = "libSceNpWebApi";
const SIGNED_OUT: u64 = 0x8055_0006;
const SCORE_INVALID_ID: u64 = 0x8055_070e;
const LIB_CONTEXT_NOT_FOUND: u64 = 0x8055_2904;
const LIB_CONTEXT_MAX: u64 = 0x8055_291a;
const LIB_CONTEXTS: u32 = 0x7fff;

/// The libSceHttp context and pool size of each Web API library context, and the last id
/// handed out.
#[derive(Default)]
struct WebApi {
    contexts: BTreeMap<u32, (u64, u64)>,
    last: u32,
}

pub(crate) fn register(registry: &mut Registry) -> Result<(), RegistryError> {
    registry.register_with_arity(
        SCORE,
        "GWnWQNXZH5M",
        "sceNpScoreCreateNpTitleCtxA",
        2,
        Arc::new(|_| Ok(Value::Integer(SIGNED_OUT))),
    )?;
    // No title context exists, so no id names a context or a request.
    for (nid, name, arity) in [
        ("G0pE+RNCwfk", "sceNpScoreDeleteNpTitleCtx", 1),
        ("gW8qyjYrUbk", "sceNpScoreCreateRequest", 1),
        ("dK8-SgYf6r4", "sceNpScoreDeleteRequest", 1),
        ("1i7kmKbX6hk", "sceNpScoreAbortRequest", 1),
        ("m1DfNRstkSQ", "sceNpScorePollAsync", 2),
    ] {
        registry.register_with_arity(
            SCORE,
            nid,
            name,
            arity,
            Arc::new(|_| Ok(Value::Integer(SCORE_INVALID_ID))),
        )?;
    }
    let web_api = Arc::new(Mutex::new(WebApi::default()));
    let shared = Arc::clone(&web_api);
    registry.register_with_arity(
        WEB_API,
        "G3AnLNdRBjE",
        "sceNpWebApiInitialize",
        2,
        Arc::new(move |args| {
            let http = args.integer(0).unwrap_or(0) as u32 as u64;
            let pool_size = args.integer(1).unwrap_or(0);
            let mut web_api = lock(&shared);
            let mut ids = (0..LIB_CONTEXTS).map(|step| (web_api.last + step) % LIB_CONTEXTS + 1);
            let Some(id) = ids.find(|id| !web_api.contexts.contains_key(id)) else {
                return Ok(Value::Integer(LIB_CONTEXT_MAX));
            };
            web_api.contexts.insert(id, (http, pool_size));
            web_api.last = id;
            Ok(Value::Integer(u64::from(id)))
        }),
    )?;
    registry.register_with_arity(
        WEB_API,
        "asz3TtIqGF8",
        "sceNpWebApiTerminate",
        1,
        Arc::new(move |args| {
            let id = args.integer(0).unwrap_or(0) as u32;
            let ended = lock(&web_api).contexts.remove(&id).is_some();
            Ok(Value::Integer(if ended {
                0
            } else {
                LIB_CONTEXT_NOT_FOUND
            }))
        }),
    )
}

fn lock(web_api: &Mutex<WebApi>) -> MutexGuard<'_, WebApi> {
    match web_api.lock() {
        Ok(web_api) => web_api,
        Err(poisoned) => poisoned.into_inner(),
    }
}
