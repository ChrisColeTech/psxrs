#![allow(clippy::expect_used)]

//! Sole-device opt-in. The real AGC submit, PS5 draw builder, cache and presenter must skip
//! unchanged bytes, show changed edge texels and refuse a cached alias with a new target.
#[path = "support/gfx10_textured.rs"]
mod textured;
#[path = "support/gfx10_title.rs"]
mod title;
#[path = "support/gfx10_words.rs"]
mod words;

use os::watch::{Stamp, Watched};
use os::{GuestAccess, RegistryError};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use title::{FREE, SIDE, Title};

const LENGTH: u64 = (SIDE * SIDE * 4) as u64;
const PROGRAM: u64 = 0x7000;

#[derive(Default)]
struct Counts {
    epoch: AtomicU64,
    bytes: AtomicU64,
    watches: AtomicU64,
}
struct Memory {
    inner: Arc<dyn GuestAccess>,
    counts: Arc<Counts>,
}
impl GuestAccess for Memory {
    fn read(&self, address: u64, bytes: &mut [u8]) -> Result<(), RegistryError> {
        self.inner.read(address, bytes)?;
        if address >= FREE && address + bytes.len() as u64 <= FREE + LENGTH {
            self.counts
                .bytes
                .fetch_add(bytes.len() as u64, Ordering::Relaxed);
        }
        Ok(())
    }
    fn write(&self, address: u64, bytes: &[u8]) -> Result<(), RegistryError> {
        self.inner.write(address, bytes)
    }
    fn watch(&self, address: u64, length: u64, since: Option<Stamp>) -> Watched {
        if (address, length) != (FREE, LENGTH) {
            return Watched::unknown();
        }
        self.counts.watches.fetch_add(1, Ordering::Relaxed);
        let stamp = Stamp {
            epoch: self.counts.epoch.load(Ordering::Relaxed),
            layout: 0,
        };
        Watched {
            stamp: Some(stamp),
            unchanged: since == Some(stamp),
        }
    }
}

fn frame() -> Vec<Vec<u32>> {
    let texture = textured::texture(FREE, (SIDE, SIDE), 0xfac, 0);
    let nearest = [0x92, 0x00ff_f000, 0, 0];
    let user = [&texture[..], &nearest].concat();
    vec![
        words::rectangles(SIDE, SIDE),
        textured::state_with(words::pixel(PROGRAM, 7, 4, &user)),
        title::display(),
        words::context(0x1e0, &[0x2504_0504]),
        textured::indexed(),
        title::flip(),
    ]
}

#[test]
fn ps5_device_watch_reuses_images_and_preserves_pixels_and_own_target_check() {
    let counts = Arc::new(Counts::default());
    let Some(title) = Title::with_access(|inner| {
        Arc::new(Memory {
            inner,
            counts: counts.clone(),
        })
    }) else {
        return;
    };
    textured::prepare(&title);
    title.put(PROGRAM, &words::program(&textured::SAMPLED, 7));
    let mut pixels = vec![[17, 34, 51, 255]; (SIDE * SIDE) as usize];
    title.put(FREE, pixels.as_flattened());
    let frame = frame();
    assert_eq!(title.submit(&frame), Ok(0));
    assert_eq!(title.frame(), pixels);
    assert_eq!(counts.bytes.load(Ordering::Relaxed), LENGTH);
    gpu::take_gfx10_times();
    gpu::take_gfx10_textures();
    for _ in 0..1000 {
        assert_eq!(title.submit(&frame), Ok(0));
    }
    let checking = std::env::var_os("PSXRS_WATCH_CHECK").is_some();
    let rereads = if checking { 1000 } else { 0 };
    assert_eq!(counts.bytes.load(Ordering::Relaxed), LENGTH * (1 + rereads));
    assert_eq!(gpu::take_gfx10_times().texture_reads.count, rereads);
    assert_eq!(gpu::take_gfx10_textures().reads, rereads);
    assert_eq!(counts.watches.load(Ordering::Relaxed), 1001);
    assert_eq!(title.frame(), pixels);
    for index in [0, pixels.len() - 1] {
        pixels[index] = [201, 83, 47, 255];
        title.put(FREE + index as u64 * 4, &pixels[index]);
        counts.epoch.fetch_add(1, Ordering::Relaxed);
        assert_eq!(title.submit(&frame), Ok(0));
        assert_eq!(title.frame(), pixels, "changed texel {index}");
    }
    // No previous draw used this new target. Checked knows only old targets; build::apart
    // must still reject the full kept range overlapping the new target, even on a skip.
    let mut alias = frame.clone();
    alias[2] = words::color(FREE + 0x100, (SIDE, SIDE), 0, 0);
    let error = title
        .submit(&alias)
        .expect_err("own target overlaps kept texture");
    assert!(
        error.to_string().contains("are in the render target"),
        "{error}"
    );
    assert_eq!(
        title.frame(),
        pixels,
        "refused draw did not replace the last frame"
    );
    let line = gpu::watch_check_lines();
    assert!(line.contains("different 0 = disagreements"), "{line}");
}
