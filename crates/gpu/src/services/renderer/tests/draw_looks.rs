#![allow(clippy::expect_used)]

//! Cut 1: a draw's first pass looks at its index range and its texture in one `watch_many`
//! and reads nothing; its second pass reads each range after that look, takes the batched
//! answers, and looks at nothing by itself. Its descriptor words are read once.

use std::sync::{Arc, Mutex};

use os::watch::{Stamp, Watched};
use os::{GuestAccess, RegistryError};
use shader::{ImageResource, ImageShape, ResourcePlan, ValueId, WordPath};

use super::look_once;
use crate::model::{Draw, Indices};
use crate::services::renderer::bindings;
use crate::services::renderer::bound::Device;
use crate::services::renderer::modules::Module;
use crate::services::renderer::pool::Pool;
use crate::services::renderer::request::{Bound, TextureBytes};
use crate::services::renderer::stages::Stage;

const AT: u64 = 0x1_0000;
const INDICES: u64 = 0x8000;
/// Where user data points to the T#.
const TABLE: u64 = 0x4000;
/// A linear 8 by 8 T# of 32-bit texels at `AT`.
const T: [u32; 8] = [
    (AT >> 8) as u32,
    (AT >> 40) as u32 | 10 << 20,
    7 | 7 << 14,
    0xfac | 9 << 28,
    7 << 13,
    0,
    0,
    0,
];

type Call = (&'static str, u64, u64);

/// Zeroed memory that logs each call in order, and answers a look "changed" with a stamp.
#[derive(Default)]
struct Guest(Mutex<Vec<Call>>);

impl Guest {
    fn calls(&self) -> Vec<Call> {
        std::mem::take(&mut *self.0.lock().expect("calls"))
    }
}

const ANSWER: Watched = Watched {
    stamp: Some(Stamp {
        epoch: 7,
        layout: 0,
    }),
    unchanged: false,
};

impl GuestAccess for Guest {
    fn read(&self, address: u64, bytes: &mut [u8]) -> Result<(), RegistryError> {
        bytes.fill(0);
        if address == TABLE {
            for (word, slot) in T.iter().zip(bytes.as_chunks_mut::<4>().0) {
                slot.copy_from_slice(&word.to_le_bytes());
            }
        }
        let call = ("read", address, bytes.len() as u64);
        self.0.lock().expect("calls").push(call);
        Ok(())
    }
    fn write(&self, _: u64, _: &[u8]) -> Result<(), RegistryError> {
        unreachable!("not written")
    }
    fn watch(&self, address: u64, length: u64, _: Option<Stamp>) -> Watched {
        self.0
            .lock()
            .expect("calls")
            .push(("watch", address, length));
        ANSWER
    }
    fn watch_many(&self, looks: &[(u64, u64, Option<Stamp>)]) -> Vec<Watched> {
        let mut calls = self.0.lock().expect("calls");
        for &(address, length, _) in looks {
            calls.push(("many", address, length));
        }
        vec![ANSWER; looks.len()]
    }
}

fn stage(resources: ResourcePlan, user_data: Vec<u32>) -> Stage {
    Stage {
        module: Arc::new(Module::binding(resources)),
        hash: 0,
        user_data,
        fetch: None,
    }
}

#[test]
fn one_look_before_any_read_and_none_after() {
    let mut resources = ResourcePlan::default();
    resources.images.push(ImageResource {
        value: ValueId(0),
        location: WordPath::user_data(0).behind(0),
        short_descriptor: false,
        shape: ImageShape::Plane,
        stored: false,
        own_pixel: false,
        descriptor: None,
        descriptor_set: 0,
        binding: 0,
    });
    let pixel = stage(resources, vec![TABLE as u32, 0]);
    let vertex = stage(ResourcePlan::default(), Vec::new());
    let draw = Draw {
        indices: Indices::Buffer {
            address: INDICES,
            wide: false,
            first: 0,
        },
        count: 3,
        instances: 1,
    };
    let (guest, mut pool) = (Guest::default(), Pool::default());
    let host = crate::services::platform::HostSpans::new();
    let device: Device = (&|_| None, &|_| None, &host, None);
    pool.draw_begins();
    look_once(&draw, (&vertex, &pixel), &guest, (device, true), &mut pool);
    let first = guest.calls();
    // The texture's layout pads its rows, so its length is the look's.
    let texture_bytes = first.last().map_or(0, |call| call.2);
    let looked = [
        ("read", TABLE, 32),
        ("many", INDICES, 6),
        ("many", AT, texture_bytes),
    ];
    assert_eq!(first, looked, "the T# read, then one call for both ranges");
    assert!(texture_bytes >= 8 * 8 * 4);
    let (indices, _) = bindings::indices(&draw, &guest, &mut pool).expect("indices");
    assert!(indices.is_some());
    let bound = bindings::bound(&pixel, &guest, device, &mut pool).expect("bound");
    let [(_, Bound::Texture(texture))] = &bound[..] else {
        panic!("one texture");
    };
    assert!(matches!(texture.bytes, TextureBytes::New(_)));
    assert_eq!(texture.stamp, ANSWER.stamp, "the batched look's stamp");
    // Reads only, of the two ranges: no look of their own, and the T# isn't read again.
    let second = guest.calls();
    assert!(second.iter().all(|call| call.0 == "read"), "{second:?}");
    let read = |at: u64, length: u64| -> u64 {
        let within = |call: &&Call| call.1 >= at && call.1 + call.2 <= at + length;
        second.iter().filter(within).map(|call| call.2).sum()
    };
    let reads = (read(TABLE, 32), read(INDICES, 6), read(AT, texture_bytes));
    assert_eq!(reads, (0, 6, texture_bytes));
    assert_eq!(second.len(), 2, "{second:?}");
}

/// A copied buffer (FLWIN-DRAW D1) is looked at in the draw's one batch, and its read takes
/// that answer: no look of its own. A buffer the program stores to is never looked at.
#[test]
fn a_copied_buffer_is_in_the_batched_look() {
    const BUFFER: u64 = 0x2000;
    let buffer = |binding, register, stored| shader::BufferResource {
        value: ValueId(binding),
        location: WordPath::user_data(register),
        stored,
        descriptor: None,
        descriptor_set: 0,
        binding,
    };
    let mut resources = ResourcePlan::default();
    resources.buffers.push(buffer(0, 0, false));
    resources.buffers.push(buffer(1, 4, true));
    let v_sharp = [BUFFER as u32, 0, 64, 0];
    let user = [v_sharp, [0x3000, 0, 64, 0]].concat();
    let pixel = stage(resources, user);
    let vertex = stage(ResourcePlan::default(), Vec::new());
    let draw = Draw {
        indices: Indices::Generated,
        count: 3,
        instances: 1,
    };
    let (guest, mut pool) = (Guest::default(), Pool::default());
    let host = crate::services::platform::HostSpans::new().copying(true);
    let device: Device = (&|_| None, &|_| None, &host, None);
    pool.draw_begins();
    look_once(&draw, (&vertex, &pixel), &guest, (device, true), &mut pool);
    assert_eq!(guest.calls(), [("many", BUFFER, 64)]);
    // Its read, by itself (the stored buffer has no live section here, so it is refused).
    let words = pixel.user_data[..4].to_vec();
    let one = stage(
        {
            let mut resources = ResourcePlan::default();
            resources.buffers.push(buffer(0, 0, false));
            resources
        },
        words,
    );
    let bound = bindings::bound(&one, &guest, device, &mut pool).expect("bound");
    let [(0, Bound::Storage(bytes))] = &bound[..] else {
        panic!("one copied buffer");
    };
    assert_eq!(bytes.len(), 64);
    assert_eq!(guest.calls(), [("read", BUFFER, 64)], "no look of its own");
}
