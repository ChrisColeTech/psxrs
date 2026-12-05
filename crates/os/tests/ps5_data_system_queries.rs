#![allow(clippy::expect_used)]

//! `libSceNpUniversalDataSystem` offline: contexts, events and properties are checked objects,
//! a post needs a registered context, and a trophy unlock fails by name.

mod support;

use std::sync::{Arc, Mutex};

use os::{Backend, Call, Registry};
use support::{QueryArgs, fixture_memory, fixture_registry, query, vec_memory};

const LIBRARY: &str = "libSceNpUniversalDataSystem";
const INITIALIZE: &str = "sjaobBgqeB4";
const CREATE_CONTEXT: &str = "5zBnau1uIEo";
const DESTROY_CONTEXT: &str = "wB7IWzGp2v0";
const CREATE_HANDLE: &str = "hT0IAEvN+M0";
const REGISTER: &str = "tpFJ8LIKvPw";
const CREATE_EVENT: &str = "p+GcLqwpL9M";
const DESTROY_EVENT: &str = "wG+84pnNIuo";
const SET: &str = "YE4dbtbz6OE";
const POST: &str = "CzkKf7ahIyU";
const SET_FLOAT: &str = "lbPlT4+QVcE";
const SET_STRING: &str = "MfDb+4Nln64";
const ABORT: &str = "jZCqWFgMehE";
const OUT: u64 = 0x1000;
const OBJECT: u64 = 0x1010;
const NAME: u64 = 0x1100;
const KEY: u64 = 0x1200;
const USER: u64 = 0x1000_0000;
const INVALID_ARGUMENT: u64 = 0x8055_3102;
const INVALID_CONTEXT: u64 = 0x8055_3104;
const CONTEXTS_FULL: u64 = 0x8055_3105;
const INVALID_USER: u64 = 0x8055_310a;
const NOT_REGISTERED: u64 = 0x8055_3120;
const ALREADY_REGISTERED: u64 = 0x8055_3121;

struct Title {
    registry: Registry,
    memory: Arc<Mutex<Vec<u8>>>,
}

impl Title {
    fn new() -> Self {
        Self {
            registry: fixture_registry(),
            memory: fixture_memory(0x800),
        }
    }

    fn call(&self, nid: &str, arguments: Vec<u64>) -> u64 {
        query(&self.registry, LIBRARY, nid, arguments, &self.memory)
    }

    fn text(&self, address: u64, text: &str) {
        let bytes = [text.as_bytes(), &[0]].concat();
        vec_memory::write(&self.memory, address, &bytes).expect("text");
    }

    fn read(&self, address: u64) -> u64 {
        let mut bytes = [0; 8];
        vec_memory::read(&self.memory, address, &mut bytes).expect("read");
        u64::from_le_bytes(bytes)
    }

    /// A new context, registered or not.
    fn context(&self, registered: bool) -> u64 {
        assert_eq!(self.call(CREATE_CONTEXT, vec![OUT, USER, 0, 0]), 0);
        let context = u64::from(self.read(OUT) as u32);
        if registered {
            assert_eq!(self.call(REGISTER, vec![context, 1, 0]), 0);
        }
        context
    }

    /// A new event called `name`, and the handle of its properties.
    fn event(&self, name: &str) -> (u64, u64) {
        self.text(NAME, name);
        assert_eq!(self.call(CREATE_EVENT, vec![NAME, 0, OUT, OBJECT]), 0);
        (self.read(OUT), self.read(OBJECT))
    }
}

#[test]
fn contexts_are_checked() {
    let title = Title::new();
    assert_eq!(title.call(INITIALIZE, vec![0]), INVALID_ARGUMENT);
    assert_eq!(title.call(INITIALIZE, vec![NAME]), 0);
    assert_eq!(title.call(CREATE_HANDLE, vec![0]), INVALID_ARGUMENT);
    assert_eq!(title.call(CREATE_HANDLE, vec![OUT]), 0);
    assert_eq!(title.read(OUT) as u32, 1);
    let create = |output, user, options| title.call(CREATE_CONTEXT, vec![output, user, 0, options]);
    assert_eq!(create(0, USER, 0), INVALID_ARGUMENT);
    assert_eq!(create(OUT, USER, 1), INVALID_ARGUMENT);
    assert_eq!(create(OUT, u64::from(u32::MAX), 0), INVALID_USER);
    let context = title.context(false);
    assert_eq!(title.call(REGISTER, vec![99, 1, 0]), INVALID_CONTEXT);
    assert_eq!(title.call(REGISTER, vec![context, 1, 5]), INVALID_ARGUMENT);
    assert_eq!(title.call(REGISTER, vec![context, 1, 0]), 0);
    let again = title.call(REGISTER, vec![context, 1, 0]);
    assert_eq!(again, ALREADY_REGISTERED);
    for _ in 1..8 {
        title.context(false);
    }
    assert_eq!(create(OUT, USER, 0), CONTEXTS_FULL);
    assert_eq!(title.call(DESTROY_CONTEXT, vec![context]), 0);
    let again = title.call(DESTROY_CONTEXT, vec![context]);
    assert_eq!(again, INVALID_CONTEXT);
    title.context(false);
}

#[test]
fn an_event_is_posted_through_a_registered_context() {
    let title = Title::new();
    let missing = title.call(CREATE_EVENT, vec![0, 0, OUT, 0]);
    assert_eq!(missing, INVALID_ARGUMENT);
    title.text(NAME, "activityStart");
    // The properties to copy are not an object.
    let unknown = title.call(CREATE_EVENT, vec![NAME, 5, OUT, 0]);
    assert_eq!(unknown, INVALID_ARGUMENT);
    let (event, object) = title.event("activityStart");
    title.text(KEY, "level");
    assert_eq!(title.call(SET, vec![object, KEY, 3]), 0);
    assert_eq!(title.call(SET, vec![object, 0, 3]), INVALID_ARGUMENT);
    // An event is not a property object.
    assert_eq!(title.call(SET, vec![event, KEY, 3]), INVALID_ARGUMENT);
    let closed = title.context(false);
    assert_eq!(title.call(POST, vec![99, 1, event, 0]), INVALID_CONTEXT);
    assert_eq!(title.call(POST, vec![closed, 1, event, 0]), NOT_REGISTERED);
    let context = title.context(true);
    assert_eq!(title.call(POST, vec![context, 1, 0, 0]), INVALID_ARGUMENT);
    assert_eq!(title.call(POST, vec![context, 1, event, 0]), 0);
    assert_eq!(title.call(DESTROY_EVENT, vec![event]), 0);
    assert_eq!(title.call(DESTROY_EVENT, vec![event]), INVALID_ARGUMENT);
    let gone = title.call(POST, vec![context, 1, event, 0]);
    assert_eq!(gone, INVALID_ARGUMENT);
}

/// Float and string properties: their checks, and a trophy id that is not an `int32` is no id.
#[test]
fn float_and_string_properties_have_their_types() {
    let title = Title::new();
    let context = title.context(true);
    let (event, object) = title.event("_UnlockTrophy");
    title.text(KEY, "_trophy_id");
    title.text(NAME + 0x40, "four");
    assert_eq!(title.call(SET_STRING, vec![object, KEY, NAME + 0x40]), 0);
    assert_eq!(
        title.call(SET_STRING, vec![object, KEY, 0]),
        INVALID_ARGUMENT
    );
    assert_eq!(
        title.call(SET_STRING, vec![object, 0, NAME]),
        INVALID_ARGUMENT
    );
    assert_eq!(
        title.call(POST, vec![context, 1, event, 0]),
        INVALID_ARGUMENT
    );
    assert_eq!(title.call(SET_FLOAT, vec![object, KEY]), 0);
    assert_eq!(title.call(SET_FLOAT, vec![event, KEY]), INVALID_ARGUMENT);
    assert_eq!(
        title.call(POST, vec![context, 1, event, 0]),
        INVALID_ARGUMENT
    );
    title.text(NAME + 0x40, "\u{e9}t\u{e9}");
    vec_memory::write(&title.memory, NAME + 0x40, &[0xff]).expect("not UTF-8");
    let bad = title.call(SET_STRING, vec![object, KEY, NAME + 0x40]);
    assert_eq!(bad, INVALID_ARGUMENT);
    assert_eq!(title.call(ABORT, vec![1]), 0);
}

/// The unlock's own check comes first; a well-formed one has no trophy service to reach. The
/// second event also shows that an event copies the properties it is made from.
#[test]
fn a_trophy_unlock_fails_by_name() {
    let title = Title::new();
    let context = title.context(true);
    let (event, object) = title.event("_UnlockTrophy");
    let unset = title.call(POST, vec![context, 1, event, 0]);
    assert_eq!(unset, INVALID_ARGUMENT);
    title.text(KEY, "_trophy_id");
    assert_eq!(title.call(SET, vec![object, KEY, 4]), 0);
    let copied = title.call(CREATE_EVENT, vec![NAME, object, OUT, 0]);
    assert_eq!(copied, 0);
    let copy = title.read(OUT);
    let negative = u64::from(u32::MAX);
    assert_eq!(title.call(SET, vec![object, KEY, negative]), 0);
    let refused = title.call(POST, vec![context, 1, event, 0]);
    assert_eq!(refused, INVALID_ARGUMENT);
    let args = QueryArgs {
        integers: vec![context, 1, copy, 0],
        memory: Arc::clone(&title.memory),
    };
    let error = title
        .registry
        .call(Call {
            backend: Backend::Native,
            thread: 1,
            module: LIBRARY,
            nid: POST,
            caller: 0x4000,
            args: &args,
        })
        .expect_err("no trophy service");
    assert!(error.to_string().contains("trophy 4"), "{error}");
}
