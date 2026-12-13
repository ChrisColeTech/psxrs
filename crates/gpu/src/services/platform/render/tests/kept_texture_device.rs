//! Device-only: compare the actual single and batch paths, including stale lookups.
use os::watch::Stamp;

use super::super::{Textures, kept_texture::take, lock};
use super::*;

fn spec(address: u64, bytes: TextureBytes, epoch: u64) -> TextureSpec {
    let request = with(address, bytes);
    let mut entries = request.vertex.bound;
    let (_, Bound::Texture(mut texture)) = entries.pop().expect("bound") else {
        panic!("texture")
    };
    texture.stamp = Some(Stamp { epoch, layout: 1 });
    texture
}

fn compare(textures: &mut Textures, lookup: &KeptTexture, current: bool) {
    let first = spec(A, TextureBytes::Kept(lookup.clone()), 11);
    let second = spec(A, TextureBytes::Kept(lookup.clone()), 12);
    let before = textures.uses;
    let state = |textures: &Textures| {
        let map = lock(&textures.held);
        map.get(&first.key).map(|held| (held.used, held.stamp))
    };
    let initial = state(textures);
    take();
    let original = textures.images(&[&first]).expect("batch");
    let old = take();
    assert_eq!((old.hits, old.vectors, old.locks), (0, 1, 2));
    assert_eq!(textures.uses, before + 1);
    let wanted = |used, stamp| {
        if current {
            Some((used, stamp))
        } else {
            initial
        }
    };
    assert_eq!(state(textures), wanted(before + 1, first.stamp));
    take();
    let found = textures.image(&second).expect("single");
    let new = take();
    assert_eq!((new.hits, new.vectors, new.locks), (1, 0, 1));
    assert_eq!((old.comparisons, new.comparisons), (1, 1));
    assert_eq!(old.bytes, lookup.bytes().len());
    assert_eq!(new.bytes, old.bytes);
    assert_eq!(textures.uses, before + 2);
    assert_eq!(state(textures), wanted(before + 2, second.stamp));
    assert!(Arc::ptr_eq(&found, &original[0]));
    assert!(Arc::ptr_eq(&found, &lookup.image));
}

#[test]
fn kept_texture_single_and_batch_use_the_looked_up_image() {
    let Some(mut device) = device() else { return };
    let textures = &mut device.held.textures;
    let first = spec(A, TextureBytes::New(bytes(3)), 1);
    take();
    textures.image(&first).expect("new");
    let new = take();
    assert_eq!((new.hits, new.vectors), (0, 1));
    let index = textures.index();
    let lookup = index.kept(&key(A)).expect("held");
    textures.limit = textures.bytes;
    compare(textures, &lookup, true);
    let changed = spec(A, TextureBytes::New(bytes(5)), 2);
    textures.image(&changed).expect("replacement");
    let newer = index.kept(&key(A)).expect("newer");
    assert!(!Arc::ptr_eq(&lookup.image, &newer.image));
    textures.limit = textures.bytes;
    compare(textures, &lookup, false);
    let other = spec(C, TextureBytes::New(bytes(7)), 3);
    textures.limit = u64::MAX;
    textures.image(&other).expect("second key");
    let again = spec(A, TextureBytes::Kept(newer.clone()), 4);
    textures.limit = 1;
    take();
    textures.image(&again).expect("over budget");
    let counts = take();
    assert_eq!((counts.hits, counts.vectors, counts.locks), (0, 1, 2));
    assert!(index.kept(&key(C)).is_none(), "A refreshed before eviction");
    assert!(index.kept(&key(A)).is_some());
    textures.image(&other).expect("evict A");
    assert!(index.kept(&key(A)).is_none());
    textures.limit = u64::MAX;
    compare(textures, &newer, false);
    let both = textures.images(&[&again, &again]).expect("batch");
    assert!(both.iter().all(|image| Arc::ptr_eq(image, &newer.image)));
    assert!(index.kept(&key(A)).is_none());
}
