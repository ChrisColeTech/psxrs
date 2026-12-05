//! libSceHttp2's context, offline: `sceHttp2Init` makes one over a libSceNet memory id and a
//! libSSL context. No connection is ever made on a console that is offline, so a context is
//! kept for its id. Only the call GTA VI imports is supplied; libSceHttp2's other calls stay
//! unregistered and stop a run by name.
//!
//! reference-matched: AnyPS5 `libSceHttp2/Export.cpp:286-296` (no concurrent requests is
//! `INVALID_VALUE` `0x817B_11FE`, SSL context 0 libSSL's `INVALID_ID` `0x8095_F006`, ids
//! counted up from 1); rps5e `ps5hle/src/http.rs:2229-2243` (ids from 1, the arguments kept).

use std::sync::{Arc, Mutex};

use crate::{Args, Registry, RegistryError, Value};

const LIB: &str = "libSceHttp2";
const NAME: &str = "sceHttp2Init";
const INVALID_VALUE: u64 = 0x817b_11fe;
const SSL_INVALID_ID: u64 = 0x8095_f006;

/// A context: its memory id, SSL context, pool size and most concurrent requests.
type Context = (u32, u32, u64, u32);

#[derive(Default)]
struct Contexts {
    live: Vec<(u32, Context)>,
    next: u32,
}

/// `sceHttp2Init(memory id, ssl context, pool size, most concurrent requests)`: the id.
fn init(contexts: &Mutex<Contexts>, args: &dyn Args) -> Result<u64, RegistryError> {
    let integer = |index| args.integer(index).unwrap_or(0);
    let (memory, ssl, pool, most) = (integer(0), integer(1), integer(2), integer(3) as i32);
    if most == 0 {
        return Ok(INVALID_VALUE);
    }
    if most < 0 {
        let detail = format!("{most} concurrent requests (a negative count is not known)");
        return Err(RegistryError::new("Unimplemented", NAME, detail));
    }
    if ssl as u32 == 0 {
        return Ok(SSL_INVALID_ID);
    }
    let mut contexts = contexts
        .lock()
        .map_err(|_| RegistryError::new(NAME, "contexts", "lock poisoned"))?;
    let id = contexts.next.max(1);
    contexts.next = id + 1;
    let context = (memory as u32, ssl as u32, pool, most as u32);
    contexts.live.push((id, context));
    Ok(u64::from(id))
}

pub(crate) fn register(registry: &mut Registry) -> Result<(), RegistryError> {
    let contexts = Arc::new(Mutex::new(Contexts::default()));
    let entry = move |args: &dyn Args| init(&contexts, args).map(Value::Integer);
    registry.register(LIB, "3JCe3lCbQ8A", NAME, Arc::new(entry))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::{Contexts, init};
    use crate::{Args, RegistryError};
    use std::sync::Mutex;

    struct Integers(Vec<u64>);

    impl Args for Integers {
        fn integer(&self, index: usize) -> Option<u64> {
            self.0.get(index).copied()
        }
        fn xmm(&self, _: usize) -> Option<u128> {
            None
        }
        fn stack(&self, _: usize) -> Option<u64> {
            None
        }
    }

    #[test]
    fn contexts_count_from_one_and_check_requests_then_ssl() {
        let contexts = Mutex::new(Contexts::default());
        let call = |values: &[u64]| init(&contexts, &Integers(values.to_vec()));
        assert_eq!(call(&[1, 0x20000, 0x10000, 0]), Ok(0x817b_11fe));
        assert_eq!(call(&[1, 0, 0x10000, 4]), Ok(0x8095_f006));
        assert_eq!(call(&[1, 0x20000, 0x10000, 4]), Ok(1));
        assert_eq!(call(&[1, 0x20000, 0x10000, 4]), Ok(2));
        let stopped: Result<u64, RegistryError> = call(&[1, 0x20000, 0, u64::from(u32::MAX)]);
        assert!(stopped.is_err(), "a negative count stops by name");
        assert_eq!(contexts.lock().unwrap().live.len(), 2);
    }
}
