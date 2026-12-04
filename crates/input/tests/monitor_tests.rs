//! The polling thread over pretend pads. No real pad is opened, read or driven here.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, mpsc};
use std::time::Duration;

use input::services::monitor::{Link, PadSource, PadSources};
use input::{Axes, Event, Monitor, Output};

/// How often the pretend pads were opened, read, and given motors or light.
#[derive(Default)]
struct Counts {
    opened: AtomicUsize,
    read: AtomicUsize,
    driven: AtomicUsize,
}

struct Pad {
    counts: Arc<Counts>,
    sent: Output,
}

impl Pad {
    fn send(&mut self, output: &Output) {
        if self.sent != *output {
            self.sent = *output;
            self.counts.driven.fetch_add(1, Ordering::SeqCst);
        }
    }
}

impl PadSource for Pad {
    fn poll(&mut self, link: &Link, wanted: &Output) {
        if self.counts.read.fetch_add(1, Ordering::SeqCst) == 0 {
            link.connected("pretend pad");
            link.buttons("pretend pad", 0, 1);
            let pushed = Axes {
                l2: 255,
                ..Axes::default()
            };
            link.axes("pretend pad", Axes::default(), pushed);
        }
        self.send(wanted);
    }

    fn deliver(&mut self, output: &Output) {
        self.send(output);
    }
}

fn start(read: bool) -> (Monitor, mpsc::Receiver<Event>, Arc<Counts>) {
    let counts = Arc::new(Counts::default());
    let opened = Arc::clone(&counts);
    let (sender, events) = mpsc::channel();
    let open = move || -> PadSources {
        opened.opened.fetch_add(1, Ordering::SeqCst);
        vec![Box::new(Pad {
            counts: opened,
            sent: Output::default(),
        })]
    };
    (Monitor::start_with(sender, read, open), events, counts)
}

const RUMBLE: Output = Output {
    large_motor: 200,
    small_motor: 10,
    light_bar: Some([1, 2, 3]),
};

#[test]
fn without_reading_no_pad_is_opened_read_or_driven() {
    let (monitor, events, counts) = start(false);
    monitor.set_output(RUMBLE);
    std::thread::sleep(Duration::from_millis(60));
    assert!(monitor.devices().is_empty());
    drop(monitor);
    for count in [&counts.opened, &counts.read, &counts.driven] {
        assert_eq!(count.load(Ordering::SeqCst), 0);
    }
    assert!(events.try_recv().is_err(), "and nothing is reported");
}

/// A source that counts the scans asked of it, as the HID pads' scan does.
struct Scanner(Arc<AtomicUsize>);

impl PadSource for Scanner {
    fn poll(&mut self, link: &Link, _wanted: &Output) {
        if link.take_rescan() {
            self.0.fetch_add(1, Ordering::SeqCst);
        }
    }

    fn deliver(&mut self, _output: &Output) {}
}

/// A device change (`Monitor::rescan`, from the window's `WM_DEVICECHANGE`) reaches the sources
/// at the next poll, once per change; without one, nothing is asked.
#[test]
fn a_device_change_asks_for_a_scan_at_the_next_poll() {
    let scans = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&scans);
    let (sender, _events) = mpsc::channel();
    let open = move || -> PadSources { vec![Box::new(Scanner(counted))] };
    let monitor = Monitor::start_with(sender, true, open);
    std::thread::sleep(Duration::from_millis(50));
    assert_eq!(scans.load(Ordering::SeqCst), 0, "no change, no scan asked");
    for wanted in 1..=2 {
        monitor.rescan();
        let deadline = std::time::Instant::now() + Duration::from_secs(20);
        while scans.load(Ordering::SeqCst) < wanted {
            assert!(std::time::Instant::now() < deadline, "the scan was asked");
            std::thread::sleep(Duration::from_millis(2));
        }
    }
    std::thread::sleep(Duration::from_millis(50));
    assert_eq!(scans.load(Ordering::SeqCst), 2, "once per change");
}

/// The normal path: opened once, its events arrive, the output reaches it, and the motors stop
/// when the monitor ends.
#[test]
fn reading_opens_reports_and_drives_the_pads() {
    let (monitor, events, counts) = start(true);
    let wait = Duration::from_secs(20);
    let connected = events.recv_timeout(wait).expect("connected");
    assert!(matches!(connected, Event::Connected { .. }));
    let button = events.recv_timeout(wait).expect("button");
    assert!(matches!(button, Event::Button { pressed: true, .. }));
    let axes = events.recv_timeout(wait).expect("axes");
    assert!(matches!(axes, Event::Axes { axes, .. } if axes.l2 == 255));
    assert_eq!(monitor.devices(), ["pretend pad"]);
    monitor.set_output(RUMBLE);
    let deadline = std::time::Instant::now() + wait;
    while counts.driven.load(Ordering::SeqCst) == 0 {
        assert!(std::time::Instant::now() < deadline, "the output arrives");
        std::thread::sleep(Duration::from_millis(5));
    }
    drop(monitor);
    assert_eq!(counts.opened.load(Ordering::SeqCst), 1);
    assert_eq!(counts.driven.load(Ordering::SeqCst), 2, "on, then off");
}
