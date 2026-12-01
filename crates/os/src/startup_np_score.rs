//! libSceNpScore (rankings), for a user who is signed out. A score title context cannot be
//! made without an account, so none ever exists, and with no context there is no request:
//! every call on one answers that its id names nothing.
//!
//! reference-matched: AnyPS5 `core/libs/prx/libSceNpScoreRanking/Export.cpp:16-21` (codes),
//! `:346-350` (the `A` create answers `SIGNED_OUT`), `:212-248, 299-303` (abort, create
//! request, delete context, delete request and poll on an id that names nothing:
//! `INVALID_ID`).

use std::sync::Arc;

use crate::{Registry, RegistryError, Value};

const SCORE: &str = "libSceNpScore";
const SIGNED_OUT: u64 = 0x8055_0006;
const SCORE_INVALID_ID: u64 = 0x8055_070e;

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
    Ok(())
}
