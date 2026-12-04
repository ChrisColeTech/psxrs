#![allow(clippy::expect_used)]

//! A PS4 texture use in checking mode (READS.md (g)): the write watch is asked before the
//! texture is read, for the range that is read, and its stamp goes with the bytes.

use std::sync::Mutex;

use os::watch::{Stamp, Watched};
use os::{GuestAccess, RegistryError};
use shader::ImageShape;

use super::texture;
use crate::model::descriptors::Texture;
use crate::services::renderer::pool::Pool;
use crate::services::renderer::request::{Bound, TextureBytes};

const AT: u64 = 0x1_0000;
const SIDE: u32 = 8;

/// Zeroed memory that logs each call in order: a look or a read, with its range.
struct Guest {
    calls: Mutex<Vec<(&'static str, u64, u64)>>,
    answer: Option<Watched>,
}

impl GuestAccess for Guest {
    fn read(&self, address: u64, bytes: &mut [u8]) -> Result<(), RegistryError> {
        bytes.fill(0);
        let call = ("read", address, bytes.len() as u64);
        self.calls.lock().expect("calls").push(call);
        Ok(())
    }

    fn write(&self, _address: u64, _bytes: &[u8]) -> Result<(), RegistryError> {
        Ok(())
    }

    fn watch(&self, address: u64, length: u64, since: Option<Stamp>) -> Watched {
        assert_eq!(since, None, "nothing kept, so nothing to compare with");
        self.calls
            .lock()
            .expect("calls")
            .push(("watch", address, length));
        self.answer.unwrap_or_default()
    }
}

/// A linear 8 by 8 T# of 32-bit texels at `AT`.
fn linear() -> Texture {
    Texture::from_words([
        (AT >> 8) as u32,
        (AT >> 40) as u32 | 10 << 20,
        (SIDE - 1) | (SIDE - 1) << 14,
        0xfac | 9 << 28,
        (SIDE - 1) << 13,
        0,
        0,
        0,
    ])
}

fn used(guest: &Guest) -> (Option<Stamp>, Vec<(&'static str, u64, u64)>) {
    let mut pool = Pool::default();
    let nothing_kept = |_: &_| None;
    let bound = texture(
        &linear(),
        ImageShape::Plane,
        (false, &nothing_kept),
        (guest, &mut pool),
    );
    let Bound::Texture(spec) = bound.expect("a texture") else {
        panic!("not a texture");
    };
    assert!(matches!(spec.bytes, TextureBytes::New(_)));
    (spec.stamp, guest.calls.lock().expect("calls").clone())
}

#[test]
fn the_watch_is_asked_first_for_the_range_that_is_read_and_its_stamp_is_kept() {
    let stamp = Stamp {
        epoch: 7,
        layout: 3,
    };
    let answer = Watched {
        stamp: Some(stamp),
        unchanged: false,
    };
    let guest = Guest {
        calls: Mutex::default(),
        answer: Some(answer),
    };
    let (kept, calls) = used(&guest);
    assert_eq!(kept, Some(stamp));
    let (first, reads) = calls.split_first().expect("calls");
    assert_eq!(first.0, "watch");
    assert!(!reads.is_empty() && reads.iter().all(|call| call.0 == "read"));
    let read: u64 = reads.iter().map(|call| call.2).sum();
    assert_eq!(
        (first.1, first.2),
        (AT, read),
        "the look covers exactly what is read"
    );
    assert_eq!(reads[0].1, AT);
}

/// A texture's look is timed with the stream's, as the write watch's looks: by itself here, as
/// no batched look of its draw answered it.
#[test]
fn a_texture_look_is_timed() {
    use crate::services::measured::{self, Span};
    let _alone = measured::measuring_alone();
    let guest = Guest {
        calls: Mutex::default(),
        answer: None,
    };
    let submit = measured::submit();
    used(&guest);
    drop(submit);
    let spans = measured::taken_spans();
    assert_eq!(spans[Span::LoneLooks as usize].0, 1);
    assert_eq!(spans[Span::Looks as usize].0, 0);
    assert_eq!(spans[Span::KeptStreams as usize].0, 0);
}

#[test]
fn memory_that_cannot_say_gives_no_stamp() {
    let guest = Guest {
        calls: Mutex::default(),
        answer: None,
    };
    let (kept, calls) = used(&guest);
    assert_eq!(kept, None);
    assert_eq!(calls[0].0, "watch");
}

/// An "unchanged" with nothing kept to use is a doubt: the texture is read in full.
#[test]
fn unchanged_with_nothing_kept_still_reads() {
    let answer = Watched {
        stamp: Some(Stamp::default()),
        unchanged: true,
    };
    let guest = Guest {
        calls: Mutex::default(),
        answer: Some(answer),
    };
    let (_, calls) = used(&guest);
    assert!(calls.iter().skip(1).any(|call| call.0 == "read"));
}
