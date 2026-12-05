#![allow(clippy::expect_used)]

mod json2_fixture;

use json2_fixture::{ALLOCATOR, CALLBACK, INITIALIZER, PARAMETER, Run, TABLE, USER, VALUE};

const INITIALIZE: &str = "Cxwy7wHq4J0";
const COUNT: &str = "RBw+4NukeGQ";
const GET_STRING: &str = "epJ6x2LV0kU";
const C_STR: &str = "L1KAkYWml-M";
const EQUALS: &str = "VbFjEs--uiA";
const SET_CALLBACK: &str = "Xbl-LYVFNEE";

/// The path a title takes: its allocator object, the initializer, a parse whose every block
/// comes from the title's `allocate`, the getters reading that memory, and a destructor that
/// hands every block back through the title's `deallocate`.
#[test]
fn a_document_lives_in_memory_from_the_titles_allocator() {
    let run = Run::new();
    // The base constructor lays down the base class's vtable; the title's then replaces it.
    assert_eq!(run.call("-hJRce8wn1U", &[0x1500]), 0x1500);
    let base = run.word(0x1500);
    assert!(base != 0 && base != TABLE);
    assert_eq!((run.word(base + 16), run.word(base + 24)), (0, 0));

    assert_eq!(run.parse("{}"), 0x8084_8110);
    assert_eq!(run.call(INITIALIZE, &[INITIALIZER, 0]), 0x8084_8120);
    run.start();
    assert_eq!(run.call(INITIALIZE, &[INITIALIZER, PARAMETER]), 0x8084_8111);
    assert_eq!(run.kind(VALUE), 0);

    let text = r#"{"name":"Burst","list":[1,-2,true,3.5,null,"x\u00e9\n"],"ok":false,
        "in":{"deep":[{"k":"v"}]},"big":18446744073709551616,"name":"Re:Newal"}"#;
    assert_eq!(run.parse(text), 0);
    // Two blocks per string (3: the first "name" was never built; a `String` and its text),
    // array (2) and object (3) (a handle and a storage), one per element (7) and two per
    // member (8: a link and its key).
    assert_eq!(run.live(), 6 + 4 + 6 + 7 + 14);
    assert_eq!((run.kind(VALUE), run.call(COUNT, &[VALUE])), (7, 5));

    // Of two members with one key the later stays.
    let name = run.member(VALUE, "name");
    assert_eq!((run.kind(name), run.word(name)), (5, VALUE));
    let string = run.call(GET_STRING, &[name]);
    assert_eq!(run.text(run.call(C_STR, &[string])), "Re:Newal");
    assert_eq!(run.string(string), "Re:Newal");
    run.put(0x1900, b"Re:Newal\0Burst\0");
    assert_eq!(run.call(EQUALS, &[string, 0x1900]), 1);
    assert_eq!(run.call(EQUALS, &[string, 0x1909]), 0);
    assert_eq!(run.call(EQUALS, &[string, 0]), 0);

    let list = run.member(VALUE, "list");
    assert_eq!((run.kind(list), run.call(COUNT, &[list])), (6, 6));
    let kinds: Vec<u64> = (0..6)
        .map(|index| run.kind(run.element(list, index)))
        .collect();
    assert_eq!(kinds, [3, 2, 1, 4, 0, 5]);
    // A scalar getter answers the address of the payload inside the value.
    let second = run.element(list, 1);
    assert_eq!(run.call("DIxvoy7Ngvk", &[second]), second + 0x10);
    assert_eq!(run.word(second + 0x10) as i64, -2);
    let third = run.element(list, 2);
    assert_eq!(run.word(run.call("zTwZdI8AZ5Y", &[third])), 1);
    assert_eq!(f64::from_bits(run.word(run.element(list, 3) + 0x10)), 3.5);
    let last = run.call(GET_STRING, &[run.element(list, 5)]);
    assert_eq!(run.text(run.call(C_STR, &[last])), "x\u{e9}\n");
    assert_eq!(run.kind(run.member(VALUE, "big")), 4);
    let deep = run.element(run.member(run.member(VALUE, "in"), "deep"), 0);
    let leaf = run.call(GET_STRING, &[run.member(deep, "k")]);
    assert_eq!(run.text(run.call(C_STR, &[leaf])), "v");

    // What is not there is the library's shared null value, zero and empty string.
    let missing = run.member(VALUE, "nothing");
    assert_eq!((run.kind(missing), missing), (0, run.element(list, 6)));
    assert_eq!(missing, run.element(VALUE, 0));
    assert_eq!(run.word(run.call("DIxvoy7Ngvk", &[name])), 0);
    let empty = run.call(GET_STRING, &[list]);
    assert_eq!(run.text(run.call(C_STR, &[empty])), "");

    // A refused text leaves the value as it was; each of these is not a document.
    let refused = [
        "{\"a\":1,}",
        "[1 2]",
        "01",
        "\"\\ud800\"",
        "tru",
        "{} x",
        "[\"a\tb\"]",
        "",
    ];
    for bad in refused {
        assert_eq!(run.parse(bad), 0x8084_8101, "{bad}");
    }
    assert_eq!((run.live(), run.call(COUNT, &[VALUE])), (37, 5));

    // An allocator that runs out is told so, gets back what the parse took, and the value
    // still holds the old document. 0x11c bytes reach the last text, which needs 0x29.
    *run.title.budget.lock().expect("budget") = 0x130;
    let nested = r#"["a","b",["cccccccccccccccccccccccccccccccc"]]"#;
    assert_eq!(run.parse(nested), 0x8084_8102);
    let notified = run.title.notified.lock().expect("notified").clone();
    assert_eq!(notified, [[ALLOCATOR, 0x8084_8102, 0x29, USER]]);
    assert_eq!((run.live(), run.call(COUNT, &[VALUE])), (37, 5));

    // A second parse replaces the document; the destructor returns the last blocks.
    *run.title.budget.lock().expect("budget") = 0x1000;
    assert_eq!(run.parse("\u{feff}[10]\0garbage"), 0);
    assert_eq!(run.live(), 3);
    assert_eq!(run.word(run.element(VALUE, 0) + 0x10), 10);
    assert_eq!(run.call("WTtYf+cNnXI", &[VALUE]), 0);
    assert_eq!((run.live(), run.kind(VALUE)), (0, 0));
    assert_eq!(run.call("PR5k1penBLM", &[INITIALIZER]), 0);
    assert_eq!(run.call("PR5k1penBLM", &[INITIALIZER]), 0x8084_8110);
}

/// A root value's null access callback is asked for what the document lacks.
#[test]
fn the_null_access_callback_answers_for_what_is_missing() {
    let run = Run::new();
    assert_eq!(
        run.call(SET_CALLBACK, &[VALUE, CALLBACK, 0x77]),
        0x8084_8110
    );
    run.start();
    assert_eq!(run.parse(r#"{"a":{"b":1}}"#), 0);
    let inner = run.member(VALUE, "a");
    assert_eq!(
        run.call(SET_CALLBACK, &[inner, CALLBACK, 0x77]),
        0x8084_8104
    );
    assert_eq!(run.call(SET_CALLBACK, &[VALUE, CALLBACK, 0x77]), 0);

    // The answer is the title's own value: here the member that does exist.
    let one = run.member(inner, "b");
    *run.title.answer.lock().expect("answer") = one;
    assert_eq!(run.member(inner, "zz"), one);
    // An answer of another type than the getter asked for does not count.
    let empty = run.call(GET_STRING, &[inner]);
    assert_eq!(run.text(run.call(C_STR, &[empty])), "");
    let asked = run.title.asked.lock().expect("asked").clone();
    assert_eq!(asked, [[0, inner, 0x77, 0], [5, inner, 0x77, 0]]);
    assert_eq!(run.call("FIjXN2TkuTs", &[VALUE]), 0);
    assert_eq!((run.live(), run.kind(VALUE)), (0, 0));
}
