#![allow(clippy::expect_used)]

//! A run of APR reads with nothing between them is fetched at once on the read lanes and
//! written in command order: every destination holds its own bytes (zeros past the file's
//! end) before the command after the run, and a failed read in a run ends the submission at
//! its offset with no later read of the run written.

#[allow(dead_code)]
#[path = "support/ampr_title.rs"]
mod ampr_title;

use ampr_title::Title;

const AMPR: &str = "libSceAmpr";
const KERNEL: &str = "libkernel";
const RESOLVE: &str = "w5fcCG+t31g";
const CONSTRUCT: &str = "8aI7R7WaOlc";
const SET_BUFFER: &str = "N-FSPA4S3nI";
const READ: &str = "mQ16-QdKv7k";
const WRITE_ADDRESS: &str = "j0+3uJMxYJY";
const SUBMIT_RESULT: &str = "ASoW5WE-UPo";
const WAIT: &str = "rqwFKI4PAiM";
const PREFIX: u64 = 0x1100;
const PATH: u64 = 0x1140;
const LIST: u64 = 0x1180;
const ID: u64 = 0x11c0;
const SIZE: u64 = 0x11c8;
const OBJECT: u64 = 0x1200;
const BUFFER: u64 = 0x2000;
const DESTINATIONS: u64 = 0x4000;
const FLAG: u64 = 0x3100;
const RESULT: u64 = 0x3200;
const SUBMISSION: u64 = 0x3220;
/// Reads in the run: more than there are lanes, so some lanes take two.
const READS: u64 = 40;

fn resolved(test: &str) -> (Title, u64) {
    let title = ampr_title::title(test);
    title.put(PREFIX, b"/app0/pack/\0");
    title.put(PATH, b"a.rpf\0");
    title.put(LIST, &PATH.to_le_bytes());
    let resolve = [PREFIX, LIST, 1, ID, SIZE, 0];
    assert_eq!(title.call(KERNEL, RESOLVE, &resolve), 0);
    assert_eq!(title.call(AMPR, CONSTRUCT, &[OBJECT]), 0);
    assert_eq!(title.call(AMPR, SET_BUFFER, &[OBJECT, BUFFER, 0x1000]), 0);
    let id = u64::from(u32::from_le_bytes(title.get(ID)));
    (title, id)
}

/// Read `n` takes `n % 12 + 1` bytes of "0123456789" (the longest run past its end) into a
/// 16-byte slot of its own. (The test title has no stack arguments, so every file offset is 0.)
fn read(title: &Title, n: u64, id: u64) {
    let args = [OBJECT, 0, 0, id, DESTINATIONS + n * 16, n % 12 + 1];
    assert_eq!(title.call(AMPR, READ, &args), 0);
}

fn submit_and_wait(title: &Title) -> [u8; 8] {
    let args = [OBJECT, 2, RESULT, SUBMISSION];
    assert_eq!(title.call(KERNEL, SUBMIT_RESULT, &args), 0);
    let id = u32::from_le_bytes(title.get(SUBMISSION));
    assert_eq!(title.call(KERNEL, WAIT, &[u64::from(id)]), 0);
    title.get(RESULT)
}

#[test]
fn a_run_of_reads_lands_whole_before_the_next_command() {
    let (title, id) = resolved("run");
    title.put(DESTINATIONS, &vec![0xee; (READS * 16) as usize]);
    for n in 0..READS {
        read(&title, n, id);
    }
    assert_eq!(title.call(AMPR, WRITE_ADDRESS, &[OBJECT, FLAG, 5]), 0);
    assert_eq!(submit_and_wait(&title), [0; 8]);
    let file = b"0123456789";
    for n in 0..READS {
        let size = (n % 12 + 1) as usize;
        let mut expected = [0xee_u8; 16];
        expected[..size].fill(0);
        let shown = size.min(file.len());
        expected[..shown].copy_from_slice(&file[..shown]);
        assert_eq!(title.get::<16>(DESTINATIONS + n * 16), expected, "read {n}");
    }
    assert_eq!(u64::from_le_bytes(title.get(FLAG)), 5);
}

#[test]
fn a_failed_read_in_a_run_writes_nothing_after_it() {
    let (title, id) = resolved("run-fails");
    title.put(DESTINATIONS, &[0xee; 64]);
    read(&title, 3, id);
    read(&title, 1, 999);
    read(&title, 2, id);
    assert_eq!(title.call(AMPR, WRITE_ADDRESS, &[OBJECT, FLAG, 5]), 0);
    // read records are 20 bytes: the failing one is the second, at 0x14
    let result = submit_and_wait(&title);
    assert_eq!(result[..4], 0x8002_0002_u32.to_le_bytes());
    assert_eq!(result[4..], 0x14_u32.to_le_bytes());
    assert_eq!(title.get::<5>(DESTINATIONS + 48), *b"0123\xee");
    assert_eq!(title.get::<8>(DESTINATIONS + 16), [0xee; 8]);
    assert_eq!(
        title.get::<8>(DESTINATIONS + 32),
        [0xee; 8],
        "after the failure"
    );
    assert_eq!(u64::from_le_bytes(title.get(FLAG)), 0);
}
