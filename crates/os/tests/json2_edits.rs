//! libSceJson2's mutable documents, the way GTA VI's NpCppWebApi builds a request: `String`s
//! and an `Object` the title holds, members inserted and assigned, an array grown, the
//! object copied into a `Value`, serialized, and every block given back.
#![allow(clippy::expect_used)]

mod json2_fixture;

use json2_fixture::{INITIALIZER, PARAMETER, Run, VALUE};

const INITIALIZER_C1: &str = "cK6bYHf-Q5E";
const INITIALIZER_D1: &str = "RujUxbr3haM";
const INITIALIZE: &str = "Cxwy7wHq4J0";
const VALUE_C1: &str = "qBMjqyBn3OM";
const VALUE_D1: &str = "WTtYf+cNnXI";
const FROM_BOOL: &str = "UeuWT+yNdCQ";
const FROM_LONG: &str = "0lLK8+kDqmE";
const FROM_REAL: &str = "sOmU4vnx3s0";
const FROM_TEXT: &str = "b9V6fmppLXY";
const FROM_OBJECT: &str = "3xUXnmUkXfo";
const ASSIGN: &str = "4zrm6VrgIAw";
const SET: &str = "IKQimvG9Wqs";
const REFER_ARRAY: &str = "nM5XqdeXFPw";
const REFER_OBJECT: &str = "-NxEk7XLkDY";
const GET_TYPE: &str = "SHtAad20YYM";
const GET_REAL: &str = "3qrge7L-AU4";
const GET_ARRAY: &str = "ONT8As5R1ug";
const GET_OBJECT: &str = "IlsmvBtMkak";
const SERIALIZE: &str = "R7FDWtcN6f8";
const COUNT: &str = "RBw+4NukeGQ";
const STRING_C1: &str = "qSmqLXXCPas";
const STRING_FROM: &str = "9KUZFjI1IxA";
const STRING_D1: &str = "cG1VE2HMl6c";
const STRING_ASSIGN: &str = "cn9svYGWKDQ";
const LENGTH: &str = "EUH+EmT-v9E";
const OBJECT_C1: &str = "OJPTonqdg0I";
const OBJECT_COPY: &str = "a+W7HHlwpBs";
const OBJECT_D1: &str = "5JmzZt8twAo";
const OBJECT_ASSIGN: &str = "urOpESTBZmo";
const OBJECT_CLEAR: &str = "oH8aBmLU+fc";
const OBJECT_INDEX: &str = "ERuf9y0DY84";
const PUSH_BACK: &str = "zQtLRTqceMY";
const BACK: &str = "bAM9Qwofus0";
const SIZE: &str = "rQGJeNjOuUk";

const OBJECT: u64 = 0x3000;
const OBJECT2: u64 = 0x3008;
const KEY_A: u64 = 0x3010;
const KEY_B: u64 = 0x3018;
const OUT: u64 = 0x3020;
const TEXTS: u64 = 0x3100;
const NUMBER: u64 = 0x3200;
const HALF: u64 = 0x3220;
const SLASH: u64 = 0x3240;
const LIST: u64 = 0x3260;
const DOCUMENT: u64 = 0x3280;
const FLAG: u64 = 0x32a0;

/// The library started by the base initializer, ended by the destructor, and started again
/// by the complete one; `VALUE` holds a parsed `[1]`.
fn start() -> Run {
    let run = Run::new();
    run.start();
    assert_eq!(run.call(INITIALIZER_D1, &[INITIALIZER]), 0);
    assert_eq!(run.parse("[1]"), 0x8084_8110);
    assert_eq!(run.call(INITIALIZER_C1, &[INITIALIZER]), INITIALIZER);
    assert_eq!(run.call(INITIALIZE, &[INITIALIZER, PARAMETER]), 0);
    run.put(TEXTS, b"b\0a\0x/y\0");
    assert_eq!(run.parse("[1]"), 0);
    run
}

#[test]
fn a_request_is_built_serialized_and_given_back() {
    let run = start();
    assert_eq!(run.call(OBJECT_C1, &[OBJECT]), OBJECT);
    run.call(STRING_FROM, &[KEY_B, TEXTS]);
    run.call(STRING_FROM, &[KEY_A, TEXTS + 2]);
    assert_eq!(
        (run.string(KEY_B), run.call(LENGTH, &[KEY_A])),
        ("b".into(), 1)
    );

    // A member is inserted null, then assigned; a second look finds the same `Value`.
    let b = run.call(OBJECT_INDEX, &[OBJECT, KEY_B]);
    assert_eq!(run.kind(b), 0);
    run.call(FROM_LONG, &[NUMBER, (-42i64) as u64]);
    assert_eq!(run.call(ASSIGN, &[b, NUMBER]), b);
    assert_eq!((run.kind(b), run.word(b + 0x10) as i64), (2, -42));
    let a = run.call(OBJECT_INDEX, &[OBJECT, KEY_A]);
    assert_eq!(run.call(OBJECT_INDEX, &[OBJECT, KEY_B]), b);

    // An array: `set` makes it, `referArray` reaches it, `push_back` copies into it.
    run.call(VALUE_C1, &[LIST]);
    run.call(SET, &[LIST, 6]);
    let array = run.call(REFER_ARRAY, &[LIST]);
    assert_eq!(run.call(SIZE, &[array]), 0);
    assert!(run.try_call(BACK, &[array], 0.0).is_err());
    run.call_real(FROM_REAL, &[HALF], 0.5);
    run.call(FROM_TEXT, &[SLASH, TEXTS + 4]);
    run.call(PUSH_BACK, &[array, HALF]);
    run.call(PUSH_BACK, &[array, SLASH]);
    let last = run.call(BACK, &[array]);
    assert_eq!(
        (run.call(SIZE, &[array]), run.kind(last), run.word(last)),
        (2, 5, LIST)
    );
    let first = run.element(LIST, 0);
    assert_eq!(run.call(GET_REAL, &[first]), first + 0x10);
    assert_eq!(f64::from_bits(run.word(first + 0x10)), 0.5);
    run.call(ASSIGN, &[a, LIST]);
    // The copy is the title's own: the original array is not shared.
    assert_ne!(run.word(a + 0x10), run.word(LIST + 0x10));

    // The object copied into a `Value`: members in key order, each child's parent the value.
    run.call(FROM_OBJECT, &[DOCUMENT, OBJECT]);
    assert_eq!(
        (
            run.call(GET_TYPE, &[DOCUMENT]),
            run.call(COUNT, &[DOCUMENT])
        ),
        (7, 2)
    );
    let held = run.call(REFER_OBJECT, &[DOCUMENT]);
    assert_eq!(held, run.call(GET_OBJECT, &[DOCUMENT]));
    assert_eq!(run.word(run.member(DOCUMENT, "a")), DOCUMENT);
    assert_eq!(
        run.word(run.element(run.member(DOCUMENT, "a"), 1)),
        run.member(DOCUMENT, "a")
    );
    assert!(run.try_call(REFER_ARRAY, &[DOCUMENT], 0.0).is_err());
    let empty = run.call(GET_ARRAY, &[DOCUMENT]);
    assert_eq!((run.call(SIZE, &[empty]), run.word(empty)), (0, 0));

    // `serialize` appends to the `String`.
    run.call(STRING_C1, &[OUT]);
    assert_eq!(run.call(SERIALIZE, &[DOCUMENT, OUT]), 0);
    let text = r#"{"a":[0.500000,"x\/y"],"b":-42}"#;
    assert_eq!(run.string(OUT), text);
    run.call(FROM_BOOL, &[FLAG, 1]);
    assert_eq!(run.call(SERIALIZE, &[FLAG, OUT]), 0);
    assert_eq!(run.string(OUT), format!("{text}true"));
    assert_eq!(run.call(LENGTH, &[OUT]), text.len() as u64 + 4);

    // A `Value` assigned its own child takes the child's document whole.
    run.call(ASSIGN, &[DOCUMENT, run.member(DOCUMENT, "a")]);
    assert_eq!((run.kind(DOCUMENT), run.call(COUNT, &[DOCUMENT])), (6, 2));
    assert_eq!(run.word(run.element(DOCUMENT, 0)), DOCUMENT);

    // Objects copied, assigned, cleared; strings assigned; everything given back.
    run.call(OBJECT_COPY, &[OBJECT2, OBJECT]);
    run.call(OBJECT_CLEAR, &[OBJECT]);
    assert_eq!(run.call(COUNT, &[VALUE]), 1);
    run.call(VALUE_D1, &[VALUE]);
    run.call(FROM_OBJECT, &[VALUE, OBJECT]);
    assert_eq!((run.kind(VALUE), run.call(COUNT, &[VALUE])), (7, 0));
    assert_eq!(run.call(OBJECT_ASSIGN, &[OBJECT, OBJECT2]), OBJECT);
    run.call(VALUE_D1, &[VALUE]);
    run.call(FROM_OBJECT, &[VALUE, OBJECT]);
    assert_eq!(run.call(COUNT, &[VALUE]), 2);
    assert_eq!(run.call(STRING_ASSIGN, &[KEY_A, KEY_B]), KEY_A);
    assert_eq!(run.string(KEY_A), "b");
    for value in [VALUE, NUMBER, HALF, SLASH, LIST, DOCUMENT, FLAG] {
        run.call(VALUE_D1, &[value]);
    }
    for object in [OBJECT, OBJECT2] {
        run.call(OBJECT_D1, &[object]);
    }
    for string in [KEY_A, KEY_B, OUT] {
        run.call(STRING_D1, &[string]);
    }
    assert_eq!(run.live(), 0);
    assert_eq!(run.call(INITIALIZER_D1, &[INITIALIZER]), 0);
    assert_eq!(run.word(INITIALIZER) & 0xff, 0);
    assert_eq!(run.call(INITIALIZE, &[INITIALIZER, PARAMETER]), 0);
}

/// What the allocator cannot give leaves documents as they were, and is told.
#[test]
fn an_allocator_that_runs_out_changes_nothing() {
    let run = start();
    run.call(OBJECT_C1, &[OBJECT]);
    run.call(STRING_FROM, &[KEY_B, TEXTS]);
    *run.title.budget.lock().expect("budget") = 0;
    assert_eq!(
        run.call(OBJECT_INDEX, &[OBJECT, KEY_B]),
        run.element(VALUE, 9)
    );
    run.call(VALUE_D1, &[VALUE]);
    run.call(FROM_TEXT, &[SLASH, TEXTS + 4]);
    assert_eq!(run.kind(SLASH), 0);
    run.call(SET, &[VALUE, 7]);
    assert_eq!(run.kind(VALUE), 0);
    assert_eq!(run.call(SERIALIZE, &[VALUE, KEY_B]), 0x8084_8102);
    assert_eq!(run.string(KEY_B), "b");
    assert_eq!(run.title.notified.lock().expect("notified").len(), 4);
    run.call(OBJECT_C1, &[OBJECT2]);
    assert!(run.try_call(OBJECT_INDEX, &[OBJECT2, KEY_B], 0.0).is_err());
    assert!(run.try_call(SET, &[VALUE, 8], 0.0).is_err());
}
