use std::sync::mpsc::{channel, sync_channel};
use std::time::{Duration, Instant};

use front::model::{Shows, VideoFrame};

use super::StopPanel;

const LIMIT: Duration = Duration::from_secs(10);

fn picture(width: u32) -> VideoFrame {
    VideoFrame {
        width,
        height: 1,
        bgra: vec![0; width as usize * 4],
    }
}

fn wait_for(panel: &StopPanel, wanted: &Shows) {
    let limit = Instant::now() + LIMIT;
    while panel.shows() != *wanted {
        assert!(Instant::now() < limit, "{:?}", panel.shows());
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// The window's thread hands pictures over while the device does not answer, and the newest is
/// the next one shown.
#[test]
fn handing_over_a_picture_never_waits_and_the_newest_is_shown() {
    let mut panel = StopPanel::default();
    assert_eq!(panel.shows(), Shows::PanelWaiting);
    let (shown, seen) = channel();
    let (go, gate) = sync_channel::<()>(0);
    let gate = std::sync::Mutex::new(gate);
    let present = move |picture: &VideoFrame| {
        shown.send(picture.width).map_err(|e| e.to_string())?;
        let gate = gate.lock().map_err(|e| e.to_string())?;
        gate.recv().map_err(|e| e.to_string())?;
        Ok(true)
    };
    panel.show(picture(1), present);
    assert_eq!(seen.recv_timeout(LIMIT), Ok(1));
    for width in 2..=50 {
        panel.show(picture(width), |_| Err("only the first is used".into()));
    }
    assert_eq!(panel.shows(), Shows::PanelWaiting, "the device is busy");
    go.send(()).expect("the first is shown");
    assert_eq!(seen.recv_timeout(LIMIT), Ok(50), "the ones between are not");
    wait_for(&panel, &Shows::Panel);
    go.send(()).expect("the newest is shown");
    assert!(seen.recv_timeout(Duration::from_millis(50)).is_err());
}

#[test]
fn a_window_that_cannot_show_it_yet_is_tried_again() {
    let mut panel = StopPanel::default();
    let tries = std::sync::atomic::AtomicU32::new(0);
    panel.show(picture(1), move |_| {
        Ok(tries.fetch_add(1, std::sync::atomic::Ordering::AcqRel) == 2)
    });
    wait_for(&panel, &Shows::Panel);
}

#[test]
fn a_lost_device_ends_the_thread_and_says_so() {
    let mut panel = StopPanel::default();
    panel.show(picture(1), |_| Err("present:\nthe device is lost".into()));
    let failed = Shows::PanelFailed("present:\nthe device is lost".into());
    wait_for(&panel, &failed);
    assert!(!failed.takes_panel(), "no more pictures are asked for");
    assert!(failed.text().ends_with("present: the device is lost)"));
    panel.show(picture(2), |_| Ok(true));
    assert_eq!(panel.shows(), failed);
}
