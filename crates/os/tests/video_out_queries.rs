#![allow(clippy::expect_used)]

// the shared fixture registers the kernel alone; this file builds its own with VideoOut
#[allow(dead_code)]
mod support;

mod video_out_fixture;

use std::sync::Arc;

use os::{Args, RegistryError, Surface};
use support::{QueryArgs, vec_memory};
use video_out_fixture::fixture;

const VIDEO: &str = "libSceVideoOut";

/// The port opens once with handle 1; index and handle errors carry VideoOut's codes.
#[test]
fn open_close_and_handles() {
    let f = fixture();
    assert_eq!(f.video("Up36PTk687E", vec![0xff, 0, 1, 0]), 0x8029_0001);
    assert_eq!(f.video("Up36PTk687E", vec![0xff, 0, 0, 0]), 1);
    assert_eq!(f.video("Up36PTk687E", vec![0xff, 0, 0, 0]), 0x8029_0009);
    assert_eq!(f.video("6kPnj51T62Y", vec![1, 0x1300]), 0);
    assert_eq!(f.word(0x1300), 1920 | 1080 << 32);
    assert_eq!(f.word(0x1310), 3);
    assert_eq!(f.video("6kPnj51T62Y", vec![2, 0x1300]), 0x8029_000b);
    assert_eq!(f.video("6kPnj51T62Y", vec![1, 0]), 0x8029_0002);
    // The PS5's output status: 1080p class, SDR, 59.94 Hz.
    assert_eq!(f.video("utPrVdxio-8", vec![1, 0x1300]), 0);
    assert_eq!((f.word(0x1300), f.word(0x1308)), (1 | 1 << 32, 3));
    assert_eq!(f.video("utPrVdxio-8", vec![2, 0x1300]), 0x8029_000b);
    assert_eq!(f.video("pA8xxaySl7A", vec![1, 1, 0]), 0, "a blend space");
    assert_eq!(f.video("pA8xxaySl7A", vec![2, 1, 0]), 0x8029_000b);
    assert_eq!(f.video("uquVH4-Du78", vec![1]), 0);
    assert_eq!(f.video("6kPnj51T62Y", vec![1, 0x1300]), 0x8029_000b);
    assert_eq!(f.video("Up36PTk687E", vec![0xff, 0, 0, 0]), 1);
}

struct Stacked(QueryArgs, u64);

impl Args for Stacked {
    fn integer(&self, index: usize) -> Option<u64> {
        self.0.integer(index)
    }
    fn xmm(&self, _: usize) -> Option<u128> {
        None
    }
    fn stack(&self, index: usize) -> Option<u64> {
        (index == 0).then_some(self.1)
    }
    fn write_memory(&self, address: u64, bytes: &[u8]) -> Result<(), RegistryError> {
        self.0.write_memory(address, bytes)
    }
}

/// `sceVideoOutSetBufferAttribute` takes its seventh argument (the pitch) from the stack and
/// zeroes the rest of the 40 bytes.
#[test]
fn set_buffer_attribute_writes_forty_bytes() {
    let f = fixture();
    vec_memory::write(&f.memory, 0x1100, &[0xaa; 40]).expect("fill");
    let args = Stacked(
        QueryArgs {
            integers: vec![0x1100, 0x8000_0000, 1, 0, 1280, 720],
            memory: Arc::clone(&f.memory),
        },
        1344,
    );
    let call = os::Call {
        backend: os::Backend::Lift,
        thread: 1,
        module: VIDEO,
        nid: "i6-sR91Wt-4",
        caller: 0,
        args: &args,
    };
    f.registry.call(call).expect("set attribute");
    assert_eq!(f.word(0x1100), 0x8000_0000 | 1 << 32);
    assert_eq!(f.word(0x1108), 1280 << 32);
    assert_eq!(f.word(0x1110), 720 | 1344 << 32);
    assert_eq!((f.word(0x1118), f.word(0x1120)), (0, 0));
}

/// Registration checks, in the reference's order, and what the GPU is told.
#[test]
fn register_and_unregister_buffers() {
    let f = fixture();
    f.attribute(1280, 1280, 1);
    let register =
        |start: u64, count: u64| f.video("w3BY+tAEiQY", vec![1, start, 0x1200, count, 0x1100]);
    assert_eq!(register(0, 2), 0x8029_000b, "the port is not open");
    assert_eq!(f.video("Up36PTk687E", vec![0xff, 0, 0, 0]), 1);
    assert_eq!(
        f.video("w3BY+tAEiQY", vec![1, 0, 0, 2, 0x1100]),
        0x8029_0002
    );
    assert_eq!(register(15, 2), 0x8029_0001);
    f.attribute(1280, 1024, 1);
    assert_eq!(register(0, 2), 0x8029_0004);
    f.attribute(1280, 1280, 2);
    assert_eq!(register(0, 2), 0x8029_0007);
    f.attribute(1280, 1344, 0);
    assert_eq!(register(0, 2), 0);
    assert_eq!(register(1, 1), 0x8029_0010);
    assert_eq!(register(2, 2), 1);
    let surfaces = f.host.registered.lock().expect("r").clone();
    assert_eq!(surfaces.len(), 4);
    assert_eq!(
        surfaces[1],
        Surface {
            address: 0x20_0000,
            width: 1280,
            height: 720,
            pitch: 1344,
            pixel_format: 0x8000_0000,
            tiled: true,
        }
    );
    assert_eq!(f.video("OcQybQejHEY", vec![1, 0x1300]), 16);
    assert_ne!(f.word(0x1300), 0);
    assert_eq!(f.video("N5KDtkIjjJ4", vec![1, 0]), 0);
    assert_eq!(f.video("N5KDtkIjjJ4", vec![1, 0]), 0x8029_0001);
    assert_eq!(f.video("U46NwOiJpys", vec![1, 0, 1, 0]), 0x8029_000a);
    assert_eq!(register(0, 2), 0, "the group and its slots are free again");
}

/// A flip presents the slot's surface, completes (at once when its flip-rate interval has
/// passed, else at a vblank), raises the flip event with its argument, and shows in the flip
/// status; a second flip while one is queued is refused when one buffer is registered.
#[test]
fn flip_presents_completes_and_raises_the_event() {
    let f = fixture();
    f.attribute(1280, 1280, 1);
    assert_eq!(f.video("Up36PTk687E", vec![0xff, 0, 0, 0]), 1);
    assert_eq!(f.video("w3BY+tAEiQY", vec![1, 0, 0x1200, 1, 0x1100]), 0);
    vec_memory::write(&f.memory, 0x1380, b"eq\0").expect("name");
    assert_eq!(f.kernel("D0OdFMjp46I", vec![0x1300, 0x1380]), 0);
    let queue = f.word(0x1300);
    assert_eq!(f.video("HXzjK9yI30k", vec![queue + 9, 1, 0]), 0x8029_000c);
    assert_eq!(f.video("HXzjK9yI30k", vec![queue, 2, 0]), 0x8029_000b);
    assert_eq!(f.video("HXzjK9yI30k", vec![queue, 1, 0x77]), 0);
    assert_eq!(f.video("U46NwOiJpys", vec![1, 16, 1, 0]), 0x8029_000a);
    assert_eq!(f.video("U46NwOiJpys", vec![1, 5, 1, 0]), 0x8029_000a);
    let mut refused = false;
    // The refusal needs the two presents inside one vblank of the last completion; a hosted CI
    // runner can stall past that, so allow many tries (each is about one frame).
    for _ in 0..32 {
        // A flip that was not due when presented completes at a vblank: wait for the queue.
        while f.video("zgXifHT9ErY", vec![1]) != 0 {
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        assert_eq!(f.video("U46NwOiJpys", vec![1, 0, 1, 0x1234]), 0);
        refused = f.video("U46NwOiJpys", vec![1, 0, 1, 0x1234]) == 0x8029_0012;
        // wait for the queued flip's event before trying again
        vec_memory::write(&f.memory, 0x1310, &1_000_000u32.to_le_bytes()).expect("timeout");
        assert_eq!(
            f.kernel("fzyMKs9kim0", vec![queue, 0x1340, 1, 0x1318, 0x1310]),
            0
        );
        if refused {
            break;
        }
    }
    assert!(
        refused,
        "a second flip of the only buffer fits no vblank gap"
    );
    assert_eq!(f.word(0x1340), 6);
    assert_eq!(f.word(0x1348) & 0xffff, (-13i16) as u16 as u64);
    assert_eq!(f.word(0x1358), 0x77);
    assert_eq!(f.video("U2JJtSqNKZI", vec![0x1340]), 0);
    assert_eq!(f.video("rWUTcKdkUzQ", vec![0x1340, 0x1320]), 0);
    assert_eq!(f.word(0x1320), 0xffff_0000_0000_1234);
    // Each flip completed since the last delivery counts: at least the one waited for, more
    // when the host stalled through vblanks before the wait (a hosted CI runner does), at most
    // the field's 4 bits.
    let count = f.video("Mt4QHHkxkOc", vec![0x1340]);
    assert!((1..=15).contains(&count), "flip count {count}");
    assert_eq!(f.video("SbU3dwp80lQ", vec![1, 0x1360]), 0);
    assert!(f.word(0x1360) >= 1);
    assert_eq!(f.word(0x1378), 0x1234);
    assert_eq!(f.word(0x1398) as u32, 0, "current buffer is slot 0");
    let presented = f.host.presented.lock().expect("p").clone();
    assert_eq!(presented[0].map(|surface| surface.address), Some(0x10_0000));
    assert_eq!(
        f.video("U46NwOiJpys", vec![1, u64::from(u32::MAX), 1, 0]),
        0
    );
    assert_eq!(f.host.presented.lock().expect("p").last(), Some(&None));
}

/// The vblank counts on its own, raises its event, and `sceVideoOutWaitVblank` returns.
#[test]
fn vblank_counts_and_wakes() {
    let f = fixture();
    assert_eq!(f.video("Up36PTk687E", vec![0xff, 0, 0, 0]), 1);
    vec_memory::write(&f.memory, 0x1380, b"eq\0").expect("name");
    assert_eq!(f.kernel("D0OdFMjp46I", vec![0x1300, 0x1380]), 0);
    let queue = f.word(0x1300);
    assert_eq!(f.video("Xru92wHJRmg", vec![queue, 1, 0x55]), 0);
    assert_eq!(f.video("j6RaAUlaLv0", vec![1]), 0);
    assert_eq!(f.video("j6RaAUlaLv0", vec![1]), 0);
    assert_eq!(f.video("1FZBKy8HeNU", vec![1, 0x1360]), 0);
    assert!(f.word(0x1360) >= 2);
    vec_memory::write(&f.memory, 0x1310, &1_000_000u32.to_le_bytes()).expect("timeout");
    assert_eq!(
        f.kernel("fzyMKs9kim0", vec![queue, 0x1340, 1, 0x1318, 0x1310]),
        0
    );
    assert_eq!(f.word(0x1340), 7);
    assert_eq!(f.video("U2JJtSqNKZI", vec![0x1340]), 1);
    assert_eq!(f.video("oNOQn3knW6s", vec![queue, 1]), 0);
    assert_eq!(f.video("oNOQn3knW6s", vec![queue, 1]), 0x8029_000c);
}
