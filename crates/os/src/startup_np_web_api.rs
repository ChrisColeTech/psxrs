//! libSceNpWebApi's library and user contexts, for a user who is signed out. Both are
//! objects with ids: a library context is made over a libSceHttp context, a user context
//! under a library context for the one local user. Nothing here needs an account; a
//! request's send is where the user is found signed out (`startup_np_web_api_requests.rs`).
//!
//! reference-matched: AnyPS5-ps4 `core/libs/prx/libSceNpWebApi/Export.cpp:9-15, 130-139,
//! 161-164` (library context ids 1 to 0x7fff in rotation, a full table, terminate); AnyPS5
//! `core/libs/prx/libSceNpWebApi/Export.cpp:19-36` (codes), `:111-128` (a user context's id
//! is its library context's id over a 16-bit counter from 1; one context per user; the
//! lookups' codes), `:242-249` (`CreateContextA`'s checks, in order), `:297-303` (delete).

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Instant;

use crate::{Registry, RegistryError, Value};

pub(crate) const LIB: &str = "libSceNpWebApi";
pub(crate) const INVALID_ARGUMENT: u64 = 0x8055_2902;
const INVALID_LIB_CONTEXT_ID: u64 = 0x8055_2903;
const LIB_CONTEXT_NOT_FOUND: u64 = 0x8055_2904;
const USER_CONTEXT_NOT_FOUND: u64 = 0x8055_2905;
const USER_CONTEXT_ALREADY_EXIST: u64 = 0x8055_290a;
const LIB_CONTEXT_MAX: u64 = 0x8055_291a;
const USER_NOT_FOUND: u64 = 0x8096_0105;
const LIB_CONTEXTS: u32 = 0x7fff;
const USER_CONTEXT_COUNTER: u32 = 0xffff;
/// The one local user (libSceUserService's initial user).
const USER: u32 = 0x1000_0000;

/// A request of a user context: its timeout in microseconds (0 is none), when it runs out
/// once sent, and whether it has run out.
#[derive(Default)]
pub(crate) struct Request {
    pub timeout: u32,
    pub end: Option<u64>,
    pub expired: bool,
}

pub(crate) struct UserContext {
    user: u32,
    pub requests: BTreeMap<u64, Request>,
}

/// A library context: its libSceHttp context and pool size, and its user contexts by id.
struct LibraryContext {
    _http: u64,
    _pool_size: u64,
    users: BTreeMap<u32, UserContext>,
}

pub(crate) struct WebApi {
    contexts: BTreeMap<u32, LibraryContext>,
    last_context: u32,
    last_user_context: u32,
    pub last_request: u32,
    pub last_scan: u64,
    started: Instant,
}

pub(crate) type Shared = Arc<Mutex<WebApi>>;

impl WebApi {
    /// Microseconds since the library's state was made (the references' process time).
    pub(crate) fn now(&self) -> u64 {
        u64::try_from(self.started.elapsed().as_micros()).unwrap_or(u64::MAX)
    }

    /// The user context an id names, or the code for the part of the id that names nothing.
    pub(crate) fn user_context(&mut self, id: u32) -> Result<&mut UserContext, u64> {
        let library = self.contexts.get_mut(&(id >> 16));
        let library = library.ok_or(LIB_CONTEXT_NOT_FOUND)?;
        library.users.get_mut(&id).ok_or(USER_CONTEXT_NOT_FOUND)
    }

    pub(crate) fn requests(&mut self) -> impl Iterator<Item = &mut Request> {
        let users = self
            .contexts
            .values_mut()
            .flat_map(|c| c.users.values_mut());
        users.flat_map(|user| user.requests.values_mut())
    }

    fn initialize(&mut self, http: u64, pool_size: u64) -> u64 {
        let mut ids = (0..LIB_CONTEXTS).map(|step| (self.last_context + step) % LIB_CONTEXTS + 1);
        let Some(id) = ids.find(|id| !self.contexts.contains_key(id)) else {
            return LIB_CONTEXT_MAX;
        };
        let context = LibraryContext {
            _http: http,
            _pool_size: pool_size,
            users: BTreeMap::new(),
        };
        self.contexts.insert(id, context);
        self.last_context = id;
        u64::from(id)
    }

    fn create_user_context(&mut self, library_id: u32, user: u32) -> u64 {
        // A user id is a signed integer: a negative one is refused before anything is read.
        if (user as i32) < 0 {
            return INVALID_ARGUMENT;
        }
        let Some(library) = self.contexts.get_mut(&library_id) else {
            return INVALID_LIB_CONTEXT_ID;
        };
        if user != USER {
            return USER_NOT_FOUND;
        }
        if library.users.values().any(|context| context.user == user) {
            return USER_CONTEXT_ALREADY_EXIST;
        }
        self.last_user_context = self.last_user_context % USER_CONTEXT_COUNTER + 1;
        let id = library_id << 16 | self.last_user_context;
        let requests = BTreeMap::new();
        library.users.insert(id, UserContext { user, requests });
        u64::from(id)
    }

    fn delete_user_context(&mut self, id: u32) -> u64 {
        if let Err(code) = self.user_context(id) {
            return code;
        }
        if let Some(library) = self.contexts.get_mut(&(id >> 16)) {
            library.users.remove(&id);
        }
        0
    }
}

pub(crate) fn register(registry: &mut Registry) -> Result<Shared, RegistryError> {
    let web_api = Arc::new(Mutex::new(WebApi {
        contexts: BTreeMap::new(),
        last_context: 0,
        last_user_context: 0,
        last_request: 0,
        last_scan: 0,
        started: Instant::now(),
    }));
    let shared = Arc::clone(&web_api);
    registry.register_with_arity(
        LIB,
        "G3AnLNdRBjE",
        "sceNpWebApiInitialize",
        2,
        Arc::new(move |args| {
            let http = args.integer(0).unwrap_or(0) as u32 as u64;
            let pool_size = args.integer(1).unwrap_or(0);
            Ok(Value::Integer(lock(&shared).initialize(http, pool_size)))
        }),
    )?;
    let shared = Arc::clone(&web_api);
    registry.register_with_arity(
        LIB,
        "asz3TtIqGF8",
        "sceNpWebApiTerminate",
        1,
        Arc::new(move |args| {
            // Its user contexts and their requests go with it.
            let id = args.integer(0).unwrap_or(0) as u32;
            let ended = lock(&shared).contexts.remove(&id).is_some();
            let code = if ended { 0 } else { LIB_CONTEXT_NOT_FOUND };
            Ok(Value::Integer(code))
        }),
    )?;
    let shared = Arc::clone(&web_api);
    registry.register_with_arity(
        LIB,
        "zk6c65xoyO0",
        "sceNpWebApiCreateContextA",
        2,
        Arc::new(move |args| {
            let library = args.integer(0).unwrap_or(0) as u32;
            let user = args.integer(1).unwrap_or(0) as u32;
            let id = lock(&shared).create_user_context(library, user);
            Ok(Value::Integer(id))
        }),
    )?;
    let shared = Arc::clone(&web_api);
    registry.register_with_arity(
        LIB,
        "XUjdsSTTZ3U",
        "sceNpWebApiDeleteContext",
        1,
        Arc::new(move |args| {
            let id = args.integer(0).unwrap_or(0) as u32;
            Ok(Value::Integer(lock(&shared).delete_user_context(id)))
        }),
    )?;
    Ok(web_api)
}

/// The tables hold whole entries under any panic: every change is one insert or removal.
pub(crate) fn lock(web_api: &Mutex<WebApi>) -> MutexGuard<'_, WebApi> {
    match web_api.lock() {
        Ok(web_api) => web_api,
        Err(poisoned) => poisoned.into_inner(),
    }
}
