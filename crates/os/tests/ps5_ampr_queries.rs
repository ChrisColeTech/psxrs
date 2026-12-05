#![allow(clippy::expect_used)]

//! AMPR command buffers through the engine: a read into guest memory (the part past the file's
//! end zeroed), an address write, the result record and the wait by id; a failed read stops its
//! submission; a counter wait holds its queue until another priority writes the counter; and the
//! buffer and submission checks.

#[allow(dead_code)]
#[path = "support/ampr_title.rs"]
mod ampr_title;

use ampr_title::Title;

const AMPR: &str = "libSceAmpr";
const KERNEL: &str = "libkernel";
const RESOLVE: &str = "w5fcCG+t31g";
const CONSTRUCT: &str = "8aI7R7WaOlc";
const SET_BUFFER: &str = "N-FSPA4S3nI";
const OFFSET: &str = "GnxKOHEawhk";
const BASE: &str = "RPCAhx-aabE";
const READ: &str = "mQ16-QdKv7k";
const WRITE_ADDRESS: &str = "j0+3uJMxYJY";
const WRITE_COUNTER: &str = "jK+yuYCI7MA";
const WAIT_COUNTER: &str = "cQb8Zr8Q0Y0";
const SUBMIT_RESULT: &str = "ASoW5WE-UPo";
const WAIT: &str = "rqwFKI4PAiM";
const BUSY: u64 = 0x8002_0010;
const MINUS_ONE: u64 = u64::MAX;
const ERRNO: u64 = 0x1030;
const PREFIX: u64 = 0x1100;
const PATH: u64 = 0x1140;
const LIST: u64 = 0x1180;
const ID: u64 = 0x11c0;
const SIZE: u64 = 0x11c8;
const OBJECTS: [u64; 2] = [0x1200, 0x1240];
const BUFFERS: [u64; 2] = [0x2000, 0x2400];
const DESTINATION: u64 = 0x3000;
const FLAG: u64 = 0x3100;
const RESULTS: [u64; 2] = [0x3200, 0x3210];
const IDS: [u64; 2] = [0x3220, 0x3228];

/// The title with `a.rpf` resolved: its id.
fn resolved(test: &str) -> (Title, u32) {
    let title = ampr_title::title(test);
    title.put(PREFIX, b"/app0/pack/\0");
    title.put(PATH, b"a.rpf\0");
    title.put(LIST, &PATH.to_le_bytes());
    assert_eq!(
        title.call(KERNEL, RESOLVE, &[PREFIX, LIST, 1, ID, SIZE, 0]),
        0
    );
    let id = u32::from_le_bytes(title.get(ID));
    for (object, buffer) in OBJECTS.iter().zip(BUFFERS) {
        assert_eq!(title.call(AMPR, CONSTRUCT, &[*object]), 0);
        assert_eq!(title.call(AMPR, SET_BUFFER, &[*object, buffer, 0x40]), 0);
    }
    (title, id)
}

fn u64_at(title: &Title, at: u64) -> u64 {
    u64::from_le_bytes(title.get(at))
}

fn submit_and_wait(title: &Title, which: usize, priority: u64) -> [u32; 2] {
    let args = [OBJECTS[which], priority, RESULTS[which], IDS[which]];
    assert_eq!(title.call(KERNEL, SUBMIT_RESULT, &args), 0);
    let id = u32::from_le_bytes(title.get(IDS[which]));
    assert_eq!(title.call(KERNEL, WAIT, &[u64::from(id)]), 0);
    let record: [u8; 8] = title.get(RESULTS[which]);
    let word = |at: usize| u32::from_le_bytes(record[at..at + 4].try_into().expect("word"));
    [word(0), word(4)]
}

#[test]
fn a_read_and_an_address_write_run_and_report() {
    let (title, id) = resolved("read");
    title.put(DESTINATION, &[0xff; 12]);
    let object = OBJECTS[0];
    assert_eq!(
        title.call(AMPR, SET_BUFFER, &[object, BUFFERS[1], 0x40]),
        BUSY
    );
    assert_eq!(title.call(AMPR, BASE, &[object]), BUFFERS[0]);
    assert_eq!(
        title.call(AMPR, READ, &[object, 0, 0, u64::from(id), DESTINATION, 12]),
        0
    );
    assert_eq!(title.call(AMPR, WRITE_ADDRESS, &[object, FLAG, 7]), 0);
    // a read record is 20 bytes with its opcode first, an address write of 7 twelve
    assert_eq!(title.call(AMPR, OFFSET, &[object]), 0x20);
    assert_eq!(title.get::<1>(BUFFERS[0]), [0x17]);
    assert_eq!(submit_and_wait(&title, 0, 0), [0, 0]);
    assert_eq!(title.get::<12>(DESTINATION), *b"0123456789\0\0");
    assert_eq!(u64_at(&title, FLAG), 7);
    // the same commands again: a second submission of the same buffer
    title.put(FLAG, &[0; 8]);
    assert_eq!(submit_and_wait(&title, 0, 6), [0, 0]);
    assert_eq!(u64_at(&title, FLAG), 7);
}

#[test]
fn a_failed_read_stops_its_submission() {
    let (title, _) = resolved("fails");
    let object = OBJECTS[0];
    assert_eq!(title.call(AMPR, WRITE_ADDRESS, &[object, FLAG, 1]), 0);
    assert_eq!(
        title.call(AMPR, READ, &[object, 0, 0, 999, DESTINATION, 4]),
        0
    );
    assert_eq!(title.call(AMPR, WRITE_ADDRESS, &[object, FLAG, 2]), 0);
    // the read at offset 8 fails with ENOENT; the second write does not run
    assert_eq!(submit_and_wait(&title, 0, 3), [0x8002_0002, 8]);
    assert_eq!(u64_at(&title, FLAG), 1);
}

#[test]
fn a_counter_wait_holds_its_queue_until_the_counter_is_written() {
    let (title, _) = resolved("counter");
    let (waiting, writing) = (OBJECTS[0], OBJECTS[1]);
    // wait until counter 3 equals 5 (access 1: 32 bits; compare 0: equal), then write the flag
    assert_eq!(title.call(AMPR, WAIT_COUNTER, &[waiting, 3, 1, 5, 0, 0]), 0);
    assert_eq!(title.call(AMPR, WRITE_ADDRESS, &[waiting, FLAG, 9]), 0);
    let args = [waiting, 1, RESULTS[0], IDS[0]];
    assert_eq!(title.call(KERNEL, SUBMIT_RESULT, &args), 0);
    std::thread::sleep(std::time::Duration::from_millis(20));
    assert_eq!(u64_at(&title, FLAG), 0, "the wait holds");
    assert_eq!(
        title.call(AMPR, WRITE_COUNTER, &[writing, 3, 1, 5, 0, 0]),
        0
    );
    assert_eq!(submit_and_wait(&title, 1, 2), [0, 0]);
    let id = u32::from_le_bytes(title.get(IDS[0]));
    assert_eq!(title.call(KERNEL, WAIT, &[u64::from(id)]), 0);
    assert_eq!(u64_at(&title, FLAG), 9);
}

#[test]
fn bad_submissions_and_full_buffers_are_refused() {
    let (title, id) = resolved("refused");
    let object = OBJECTS[0];
    // nothing written yet, a priority above 6, an unknown id to wait on
    assert_eq!(
        title.call(KERNEL, SUBMIT_RESULT, &[object, 0, 0, 0]),
        MINUS_ONE
    );
    assert_eq!(u32::from_le_bytes(title.get(ERRNO)), 22);
    assert_eq!(title.call(AMPR, WRITE_ADDRESS, &[object, FLAG, 1]), 0);
    assert_eq!(
        title.call(KERNEL, SUBMIT_RESULT, &[object, 7, 0, 0]),
        MINUS_ONE
    );
    assert_eq!(title.call(KERNEL, WAIT, &[77]), MINUS_ONE);
    assert_eq!(u32::from_le_bytes(title.get(ERRNO)), 3);
    // 0x40 bytes: 8 used, two reads of 20 fit, a third does not
    let read = [object, 0, 0, u64::from(id), DESTINATION, 4];
    assert_eq!(title.call(AMPR, READ, &read), 0);
    assert_eq!(title.call(AMPR, READ, &read), 0);
    assert_eq!(title.call(AMPR, READ, &read), BUSY);
    assert_eq!(title.call(AMPR, OFFSET, &[object]), 0x30);
}
