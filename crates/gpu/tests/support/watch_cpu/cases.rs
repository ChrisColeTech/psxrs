use std::sync::Mutex;

use os::watch::{Stamp, Watched};
use os::{GuestAccess, RegistryError};
use shader::ImageShape;

use super::{
    ps5,
    request::{Bound, TextureSpec},
};
use crate::model::gfx10::surfaces::{Format, Layout, Rendered, Target};
use crate::services::{gfx10::Checked, platform, watch_check};

const AT: u64 = 0x10_0000;
const LENGTH: usize = 2048;
const WORDS: [u32; 8] = [
    0x1000,
    56 << 20 | 3 << 30,
    15 | 7 << 14,
    0x9000_0fac,
    0,
    0,
    0,
    0,
];

struct State {
    bytes: Vec<u8>,
    stamp: Stamp,
    reads: usize,
    watches: usize,
    unknown: bool,
    denied: bool,
}
struct Memory(Mutex<State>);
impl Memory {
    fn new() -> Self {
        Self(Mutex::new(State {
            bytes: vec![17; LENGTH],
            stamp: Stamp {
                epoch: 1,
                layout: 0,
            },
            reads: 0,
            watches: 0,
            unknown: false,
            denied: false,
        }))
    }
    fn edit(&self, edit: impl FnOnce(&mut State)) {
        edit(&mut self.0.lock().expect("state"));
    }
    fn reads(&self) -> usize {
        self.0.lock().expect("state").reads
    }
}
impl GuestAccess for Memory {
    fn read(&self, at: u64, bytes: &mut [u8]) -> Result<(), RegistryError> {
        let mut state = self.0.lock().expect("state");
        state.reads += 1;
        if state.denied {
            return Err(RegistryError::new(
                "test",
                "read",
                format!("{at:#x}+{:#x}", bytes.len()),
            ));
        }
        let start = (at - AT) as usize;
        bytes.copy_from_slice(&state.bytes[start..start + bytes.len()]);
        Ok(())
    }
    fn write(&self, at: u64, bytes: &[u8]) -> Result<(), RegistryError> {
        self.edit(|state| {
            let start = (at - AT) as usize;
            state.bytes[start..start + bytes.len()].copy_from_slice(bytes);
            state.stamp.epoch += 1;
        });
        Ok(())
    }
    fn watch(&self, at: u64, length: u64, since: Option<Stamp>) -> Watched {
        assert_eq!((at, length), (AT, LENGTH as u64));
        let mut state = self.0.lock().expect("state");
        state.watches += 1;
        if state.unknown {
            return Watched::unknown();
        }
        Watched {
            stamp: Some(state.stamp),
            unchanged: since == Some(state.stamp),
        }
    }
}

type Cache = Option<(Vec<u8>, Option<Stamp>)>;
fn bind(memory: &Memory, cache: &Cache, rendered: &Rendered) -> Result<TextureSpec, String> {
    let lookup = |_: &_| {
        cache
            .as_ref()
            .map(|(bytes, stamp)| platform::kept(bytes.clone(), *stamp))
    };
    let check = |at, length| rendered.check_memory(at, length);
    let checked = Checked::new(memory, &check);
    match ps5::bound(WORDS, ImageShape::Plane, rendered, &checked, &lookup) {
        Ok(Bound::Texture(texture)) => Ok(texture),
        Ok(_) => Err("not a memory texture".to_owned()),
        Err(error) => Err(error.to_string()),
    }
}
fn use_texture(memory: &Memory, cache: &mut Cache) -> Vec<u8> {
    let texture = bind(memory, cache, &Rendered::default()).expect("PS5 texture caller");
    let bytes = texture.bytes.bytes().to_vec();
    *cache = Some((bytes.clone(), texture.stamp));
    bytes
}

#[test]
fn ps5_1000_unchanged_uses_do_not_reread() {
    let memory = Memory::new();
    let mut cache = None;
    assert_eq!(use_texture(&memory, &mut cache), vec![17; LENGTH]);
    assert_eq!(memory.reads(), 1);
    for _ in 0..1000 {
        assert_eq!(use_texture(&memory, &mut cache), vec![17; LENGTH]);
    }
    let expected = if watch_check::checking() { 1001 } else { 1 };
    assert_eq!(
        memory.reads(),
        expected,
        "PS5 skipped uses must not call the full-read fallback"
    );
    assert_eq!(
        memory.0.lock().expect("state").watches,
        1001,
        "one watch per use"
    );
}

#[test]
fn ps5_first_and_last_texel_changes_and_layout_changes_are_read() {
    let memory = Memory::new();
    let mut cache = None;
    use_texture(&memory, &mut cache);
    for offset in [0, LENGTH - 4] {
        memory
            .write(AT + offset as u64, &[1, 2, 3, 4])
            .expect("write");
        let before = memory.reads();
        let found = use_texture(&memory, &mut cache);
        assert_eq!(&found[offset..offset + 4], &[1, 2, 3, 4]);
        assert_eq!(memory.reads(), before + 1);
    }
    // A remap may zero memory without a write-watch event: layout, not epoch, must change.
    memory.edit(|state| {
        state.bytes.fill(0);
        state.stamp.layout += 1;
    });
    assert_eq!(use_texture(&memory, &mut cache), vec![0; LENGTH]);
    assert_eq!(memory.reads(), 4);
    memory.edit(|state| {
        state.denied = true;
        state.stamp.layout += 1;
    });
    let error = bind(&memory, &cache, &Rendered::default())
        .err()
        .expect("protection refusal");
    assert!(error.contains("0x100000+0x800"), "{error}");
}

#[test]
fn ps5_unknown_old_image_and_wrong_length_never_skip() {
    let memory = Memory::new();
    let mut cache = None;
    use_texture(&memory, &mut cache);
    memory.edit(|state| state.unknown = true);
    for _ in 0..3 {
        use_texture(&memory, &mut cache);
    }
    assert_eq!(
        memory.reads(),
        4,
        "an old image without write watch always reads"
    );
    assert_eq!(cache.as_ref().expect("cache").1, None);
    memory.edit(|state| state.unknown = false);
    cache = Some((
        vec![17; 8],
        Some(Stamp {
            epoch: 1,
            layout: 0,
        }),
    ));
    assert_eq!(use_texture(&memory, &mut cache).len(), LENGTH);
    assert_eq!(memory.reads(), 5, "wrong length reads the whole range");
}

#[test]
fn ps5_cached_texture_over_target_or_htile_cannot_skip_the_check() {
    let memory = Memory::new();
    let mut cache = None;
    use_texture(&memory, &mut cache);
    for (address, htile) in [(AT - 256, 0), (AT * 2, AT)] {
        let mut rendered = Rendered::default();
        rendered.add(Target {
            address,
            layout: Layout {
                width: 128,
                height: 128,
                swizzle: 24,
                format: Format::Depth(3),
                stencil: 0,
                htile,
                levels: 1,
                level: 0,
            },
        });
        let error = bind(&memory, &cache, &rendered)
            .err()
            .expect("alias refused");
        assert!(error.contains("are in the render target"), "{error}");
    }
    let state = memory.0.lock().expect("state");
    assert_eq!(state.reads, 1, "Checked refused before the underlying read");
    assert_eq!(
        state.watches, 1,
        "Checked did not vouch for forbidden bytes"
    );
}
