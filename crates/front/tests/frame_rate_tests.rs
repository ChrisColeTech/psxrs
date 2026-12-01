//! The rate in the window's title and the title's text.

use front::model::frame_rate::{FrameRate, Frames, caption};

fn running(shown: u64) -> Frames {
    Frames {
        shown,
        running: true,
    }
}

#[test]
fn a_steady_run_shows_its_rate_over_the_real_time_passed() {
    let mut rate = FrameRate::default();
    assert_eq!(rate.sample(5.0, running(1)), None, "one frame has no rate");
    assert_eq!(rate.sample(5.5, running(16)), None);
    assert_eq!(rate.sample(6.0, running(31)), Some(30.0));
    assert_eq!(rate.sample(6.5, running(60)), Some(30.0), "once a second");
    // a late sample divides by the time that really passed
    assert_eq!(rate.sample(8.0, running(91)), Some(30.0));
}

#[test]
fn a_stalled_run_falls_to_zero_and_recovers() {
    let mut rate = FrameRate::default();
    rate.sample(0.0, running(1));
    assert_eq!(rate.sample(1.0, running(61)), Some(60.0));
    assert_eq!(rate.sample(2.0, running(76)), Some(15.0));
    assert_eq!(rate.sample(3.0, running(76)), Some(0.0));
    assert_eq!(rate.sample(4.0, running(76)), Some(0.0));
    assert_eq!(rate.sample(5.0, running(96)), Some(20.0));
}

#[test]
fn nothing_is_shown_before_the_first_frame() {
    let mut rate = FrameRate::default();
    for second in 0..20 {
        assert_eq!(rate.sample(f64::from(second), running(0)), None);
    }
    // the wait for the first frame is not part of the rate
    assert_eq!(rate.sample(20.0, running(1)), None);
    assert_eq!(rate.sample(21.0, running(11)), Some(10.0));
}

#[test]
fn a_stopped_run_shows_nothing_at_once() {
    let mut rate = FrameRate::default();
    rate.sample(0.0, running(1));
    assert_eq!(rate.sample(1.0, running(61)), Some(60.0));
    let stopped = Frames {
        shown: 62,
        running: false,
    };
    assert_eq!(rate.sample(1.016, stopped), None);
    assert_eq!(rate.sample(9.0, stopped), None);
}

#[test]
fn the_title_is_nxrs_form() {
    let title = front::window_title("Neptunia");
    assert_eq!(caption(&title, None), "Neptunia - psxrs");
    assert_eq!(
        caption(&title, Some(14.23)),
        "Neptunia - psxrs  |  14.2 FPS"
    );
    assert_eq!(caption(&title, Some(0.0)), "Neptunia - psxrs  |  0.0 FPS");
}

#[test]
fn status_reports_the_same_frames_and_rate() {
    let status = front::model::Status::new((1280, 720), false, "lift");
    let text = status.text(&[]);
    assert!(text.contains("\nframe 0\nfps 0.0\nframes_reason no frame"));
    status
        .frames
        .store(142, std::sync::atomic::Ordering::Release);
    status.set_fps(14.23);
    let text = status.text(&[]);
    assert!(
        text.contains("\nframe 142\nfps 14.2\nframes_reason none\n"),
        "{text}"
    );
}
