#![allow(clippy::expect_used)]

//! Ngs2 systems and racks in buffers from the title's own allocator: what its handlers are
//! given, when and in which order they are called, that they may call the library, and what
//! happens when they fail.

mod ngs2_allocator_fixture;
#[allow(dead_code)]
mod support;

use ngs2_allocator_fixture::{
    ALLOCATE, ALLOCATOR, Answers, BUFFERS, FREE, INFO, OUT, Title, USER_DATA, VOICE, WORKS,
};

const CREATE: &str = "mPYgU4oYpuY";
const CREATE_RACK: &str = "U546k6orxQo";
const DESTROY: &str = "u-WrYDaJA3k";
const DESTROY_RACK: &str = "lCqD7oycmIM";
const CREATE_SUPPLIED: &str = "koBbCMvOKWw";
const QUERY_RACK: &str = "0eFLVCfWVds";
const SAMPLER: u64 = 0x1000;
const MASTERING: u64 = 0x3000;

/// What the allocating handler is given: the size and the title's data, and nothing else (there
/// is no alignment).
fn asked(bytes: u64) -> [u64; 8] {
    [0, bytes, 0, 0, 0, 0, 0, USER_DATA]
}

/// What it left for the freeing one, for the buffer that it gave as the `number`th.
fn left(number: u64, bytes: u64) -> [u64; 8] {
    [number * BUFFERS, bytes, number, 0, 0, 0, 0, USER_DATA]
}

fn system(title: &Title) -> u64 {
    assert_eq!(title.call(CREATE, &[0, ALLOCATOR, OUT]), Ok(0));
    title.words(OUT)[0]
}

fn rack(title: &Title, system: u64, id: u64) -> u64 {
    let arguments = [system, id, 0, ALLOCATOR, OUT];
    assert_eq!(title.call(CREATE_RACK, &arguments), Ok(0));
    title.words(OUT)[0]
}

/// The size that the library asks of a title for a rack.
fn queried(title: &Title, id: u64) -> u64 {
    assert_eq!(title.call(QUERY_RACK, &[id, 0, INFO]), Ok(0));
    title.words(INFO)[1]
}

#[test]
fn handlers_get_the_size_and_the_titles_data_and_free_racks_before_their_system() {
    let title = Title::new();
    let system = system(&title);
    assert_eq!(system, BUFFERS, "the buffer is the handle");
    assert_eq!(title.handled(), [(ALLOCATE, asked(0x400))]);
    let sizes = [SAMPLER, MASTERING, SAMPLER].map(|id| queried(&title, id));
    assert_eq!(sizes[..2], [0x400 + 256 * 0x100, 0x400 + 0x100]);
    for (index, id) in [SAMPLER, MASTERING, SAMPLER].into_iter().enumerate() {
        let handle = rack(&title, system, id);
        assert_eq!(handle, (index as u64 + 2) * BUFFERS);
        assert_eq!(title.handled(), [(ALLOCATE, asked(sizes[index]))]);
    }
    assert_eq!(title.call(VOICE, &[2 * BUFFERS, 255, OUT]), Ok(0));
    assert_eq!(title.words(OUT)[0], 2 * BUFFERS + 0x400 + 255 * 0x100);

    title.put(INFO, u64::MAX);
    assert_eq!(title.call(DESTROY_RACK, &[3 * BUFFERS, INFO]), Ok(0));
    assert_eq!(title.words(INFO), [0; 8], "cleared");
    assert_eq!(title.handled(), [(FREE, left(3, sizes[1]))]);
    let again = title.call(DESTROY_RACK, &[3 * BUFFERS, INFO]);
    assert_eq!((again, title.handled()), (Ok(0x804a_8202), vec![]));

    title.put(INFO, u64::MAX);
    assert_eq!(title.call(DESTROY, &[system, INFO]), Ok(0));
    assert_eq!(title.words(INFO), [0; 8]);
    let freed = [(2, sizes[0]), (4, sizes[2]), (1, 0x400)];
    let freed = freed.map(|(number, bytes)| (FREE, left(number, bytes)));
    assert_eq!(
        title.handled(),
        freed,
        "the racks by handle, then the system"
    );
    let again = title.call(DESTROY, &[system, INFO]);
    assert_eq!((again, title.handled()), (Ok(0x804a_8201), vec![]));
}

#[test]
fn arguments_are_checked_before_a_handler_is_called() {
    let title = Title::new();
    assert_eq!(title.call(CREATE, &[0, ALLOCATOR, 0]), Ok(0x804a_8010));
    let no_system = [0x1234, SAMPLER, 0, ALLOCATOR, OUT];
    assert_eq!(title.call(CREATE_RACK, &no_system), Ok(0x804a_8201));
    let error = title.call(CREATE, &[0, 0, OUT]).expect_err("no allocator");
    assert!(error.contains("without its handlers"), "{error}");
    let system = system(&title);
    title.handled();
    let reverb = [system, 0x2001, 0, ALLOCATOR, OUT];
    let error = title.call(CREATE_RACK, &reverb).expect_err("a reverb rack");
    assert!(error.contains("0x2001"), "{error}");
    let no_output = [system, SAMPLER, 0, ALLOCATOR, 0];
    assert_eq!(title.call(CREATE_RACK, &no_output), Ok(0x804a_8010));
    let arguments = [system, SAMPLER, 0, ALLOCATOR, OUT];
    for (offset, handler) in [(0, ALLOCATE), (8, FREE)] {
        title.put(ALLOCATOR + offset, 0);
        for (nid, arguments) in [
            (CREATE, &[0, ALLOCATOR, OUT][..]),
            (CREATE_RACK, &arguments[..]),
        ] {
            let error = title.call(nid, arguments).expect_err("no handler");
            assert!(error.contains("without its handlers"), "{error}");
        }
        title.put(ALLOCATOR + offset, handler);
    }
    assert_eq!(title.handled(), []);
}

#[test]
fn a_failed_or_empty_allocation_stops_by_name_and_makes_nothing() {
    let failed = Answers {
        allocate: 0x8000_0001,
        ..WORKS
    };
    let empty = Answers {
        gives: false,
        ..WORKS
    };
    for (answers, reason) in [(failed, "answered 0x80000001"), (empty, "gave no buffer")] {
        let title = Title::new();
        let system = system(&title);
        title.handled();
        *title.answers.lock().expect("answers") = answers;
        title.put(OUT, u64::MAX);
        let rack = [system, SAMPLER, 0, ALLOCATOR, OUT];
        for (nid, name, arguments) in [
            (CREATE, "SystemCreate", &[0, ALLOCATOR, OUT][..]),
            (CREATE_RACK, "RackCreate", &rack[..]),
        ] {
            let error = title.call(nid, arguments).expect_err(reason);
            assert!(error.contains(name) && error.contains(reason), "{error}");
            assert_eq!(title.handled().len(), 1, "once, and nothing is freed");
            assert_eq!(title.words(OUT)[0], u64::MAX, "no handle is written");
        }
        *title.answers.lock().expect("answers") = WORKS;
        assert_eq!(title.call(DESTROY, &[system, 0]), Ok(0));
        assert_eq!(title.handled(), [(FREE, left(1, 0x400))], "no rack is left");
    }
}

#[test]
fn a_free_that_fails_is_the_answer_or_stops_by_name_for_a_systems_rack() {
    let title = Title::new();
    let (system, code) = (system(&title), 0x8000_0002);
    let first = rack(&title, system, MASTERING);
    let fails = Answers {
        free: code,
        ..WORKS
    };
    *title.answers.lock().expect("answers") = fails;
    assert_eq!(title.call(DESTROY_RACK, &[first, 0]), Ok(code));
    rack(&title, system, MASTERING);
    title.handled();
    let error = title.call(DESTROY, &[system, 0]).expect_err("its rack");
    assert!(
        error.contains("freeing a rack answered 0x80000002"),
        "{error}"
    );
    assert_eq!(title.handled().len(), 1, "the system's is not freed");
    let alone = Title::new();
    let system = self::system(&alone);
    *alone.answers.lock().expect("answers") = fails;
    assert_eq!(alone.call(DESTROY, &[system, 0]), Ok(code));
}

/// A handler that stops is the call's error, and its slot is used again: more failures than a
/// page has slots map no second one.
#[test]
fn a_handler_that_stops_gives_its_slot_back() {
    let title = Title::new();
    let stops = Answers {
        stops: true,
        ..WORKS
    };
    *title.answers.lock().expect("answers") = stops;
    let mut mapped = Vec::new();
    for _ in 0..300 {
        let error = title.call(CREATE, &[0, ALLOCATOR, OUT]);
        assert!(error.expect_err("it stops").contains("stopped"));
        mapped.push(title.memory());
    }
    assert_eq!(mapped.first(), mapped.last(), "one page for all of them");
    *title.answers.lock().expect("answers") = WORKS;
    assert_eq!(title.call(CREATE, &[0, ALLOCATOR, OUT]), Ok(0));
}

/// A buffer that the title supplied is handed back, also when its address was once allocated;
/// its system's allocated racks are still freed.
#[test]
fn a_supplied_buffer_is_handed_back_without_a_handler() {
    let title = Title::new();
    let handle = system(&title);
    title.put(INFO, handle);
    assert_eq!(title.call(CREATE_SUPPLIED, &[0, INFO, OUT]), Ok(0));
    let rack = rack(&title, handle, MASTERING);
    title.handled();
    assert_eq!(title.call(DESTROY, &[handle, INFO]), Ok(0));
    assert_eq!(title.words(INFO)[..2], [handle, 0x400]);
    let freed = title.handled();
    assert_eq!((freed.len(), freed[0].0, freed[0].1[0]), (1, FREE, rack));
}
