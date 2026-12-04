use std::time::Duration;

use super::{AudioUse, Device};

/// A device's first buffer is no gap, a later one that finds nothing waiting is; buffers of
/// zeros are counted apart; the totals are added up over the devices and taken once, with each
/// device's own line, and a closed device is reported once more and then dropped. (One test:
/// the totals are the process's, and no other unit test opens a device.)
#[test]
fn an_empty_queue_is_a_gap_after_the_first_buffer() {
    AudioUse::take();
    let (mut stereo, mut mono) = (Device::opened(2, 48_000), Device::opened(1, 48_000));
    let opened = AudioUse::take().opened;
    let ms = Duration::from_millis;
    // 480 frames of two channels, and 960 of one: 10 and 20 ms.
    stereo.given(&[1; 960], 0, ms(0), Some(0));
    stereo.given(&[0; 960], 2, ms(5), Some(240));
    stereo.given(&[-1; 960], 0, ms(40), Some(1_440));
    mono.given(&[0; 960], 0, ms(0), None);
    let taken = AudioUse::take();
    assert_eq!(
        (taken.opened, taken.buffers, taken.silent, taken.empty),
        (opened, 4, 2, 1)
    );
    assert_eq!(taken.milliseconds, 50);
    let ports: Vec<_> = taken.ports.iter().rev().take(2).rev().collect();
    let (stereo_use, mono_use) = (ports[0], ports[1]);
    assert_eq!(stereo_use.device + 1, mono_use.device);
    assert_eq!((stereo_use.buffers, stereo_use.underruns), (3, 1));
    assert_eq!((stereo_use.depth_max, stereo_use.depth_sum), (2, 2));
    // 1,440 frames is 30 ms of sound in 40 ms: 10 ms behind.
    assert_eq!(stereo_use.drift, Some(-10_000));
    assert_eq!((mono_use.buffers, mono_use.drift), (1, None));
    drop(mono);
    let after = AudioUse::take();
    assert_eq!(after.buffers, 0);
    let closed: Vec<_> = after.ports.iter().filter(|port| port.closed).collect();
    assert_eq!(closed.len(), 1);
    assert_eq!(closed[0].device, mono_use.device);
    assert!(
        !AudioUse::take()
            .ports
            .iter()
            .any(|port| port.device == mono_use.device)
    );
    drop(stereo);
    assert!(opened >= 2);
}
