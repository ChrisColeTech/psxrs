use super::{AudioUse, Device};

/// A device's first buffer is no gap, a later one that finds nothing waiting is; buffers of
/// zeros are counted apart; the totals are added up over the devices and taken once. (One
/// test: the totals are the process's, and no other unit test opens a device.)
#[test]
fn an_empty_queue_is_a_gap_after_the_first_buffer() {
    AudioUse::take();
    let (mut stereo, mut mono) = (Device::opened(2), Device::opened(1));
    let opened = AudioUse::take().opened;
    // 480 frames of two channels, and 960 of one: 10 and 20 ms.
    stereo.given(&[1; 960], 0);
    stereo.given(&[0; 960], 2);
    stereo.given(&[-1; 960], 0);
    mono.given(&[0; 960], 0);
    let taken = AudioUse::take();
    let wanted = AudioUse {
        opened,
        buffers: 4,
        silent: 2,
        empty: 1,
        milliseconds: 50,
    };
    assert_eq!(taken, wanted);
    assert_eq!(AudioUse::take().buffers, 0);
    assert!(opened >= 2);
}
