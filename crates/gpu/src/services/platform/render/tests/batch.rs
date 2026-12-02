use super::Load;
use crate::constants::{BATCH_BYTES, BATCH_DRAWS, BATCH_IMAGES, BATCH_SAMPLERS};

/// Each limit ends a batch by itself, at exactly its number.
#[test]
fn each_limit_ends_a_batch() {
    let below = Load {
        draws: BATCH_DRAWS - 1,
        samplers: BATCH_SAMPLERS - 1,
        images: BATCH_IMAGES - 1,
        bytes: BATCH_BYTES - 1,
    };
    assert!(!Load::default().is_full() && !below.is_full());
    let none = Load::default();
    for one in [
        Load { draws: 1, ..none },
        Load {
            samplers: 1,
            ..none
        },
        Load { images: 1, ..none },
        Load { bytes: 1, ..none },
    ] {
        let mut load = below;
        load.add(one);
        assert!(load.is_full(), "{one:?}");
    }
}
