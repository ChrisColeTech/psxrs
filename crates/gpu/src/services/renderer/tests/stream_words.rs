#![allow(clippy::expect_used)]

//! S7c-3: an integer stream's words are made once for kept bytes and handed out again while
//! those exact bytes are kept; new bytes, another conversion or read bytes make them again.

use std::sync::Arc;

use os::watch::Stamp;

use crate::model::descriptors::BufferView;
use crate::services::renderer::attributes::integers;
use crate::services::renderer::pool::Pool;
use crate::services::renderer::request::StreamBytes;

const AT: (u64, u64) = (0x1000, 64);

fn view(data_format: u32) -> BufferView {
    BufferView {
        address: AT.0,
        stride: 8,
        records: 8,
        data_format,
        number_format: 4,
    }
}

fn kept(pool: &mut Pool, bytes: &[u8], epoch: u64) -> Arc<[u8]> {
    let stamp = Stamp { epoch, layout: 0 };
    pool.streams.keep(AT, bytes, false, stamp);
    pool.streams.share(AT, stamp).expect("kept")
}

fn words(pool: &mut Pool, bytes: &StreamBytes, format: u32) -> StreamBytes {
    let integers = integers(&view(format)).expect("an integer format");
    pool.stream_words((AT, bytes), (integers, 8, 0))
}

#[test]
fn kept_stream_words_are_made_once_for_the_same_bytes() {
    let mut pool = Pool::default();
    let bytes: Vec<u8> = (0..64).collect();
    let first = StreamBytes::Kept(kept(&mut pool, &bytes, 1));
    let (StreamBytes::Kept(a), StreamBytes::Kept(b)) =
        (words(&mut pool, &first, 10), words(&mut pool, &first, 10))
    else {
        panic!("kept bytes give kept words");
    };
    assert!(Arc::ptr_eq(&a, &b), "made once");
    let read = StreamBytes::Read(bytes.clone());
    let StreamBytes::Read(made) = words(&mut pool, &read, 10) else {
        panic!("read bytes are made into words now");
    };
    assert_eq!(*made, *a, "the same conversion");
    let StreamBytes::Kept(other) = words(&mut pool, &first, 3) else {
        panic!("kept");
    };
    assert!(!Arc::ptr_eq(&a, &other), "another format is made again");
    let mut changed = bytes.clone();
    changed[9] ^= 0x40;
    let second = StreamBytes::Kept(kept(&mut pool, &changed, 2));
    let StreamBytes::Kept(again) = words(&mut pool, &second, 10) else {
        panic!("kept");
    };
    assert_ne!(*again, *a, "new bytes give new words");
}
