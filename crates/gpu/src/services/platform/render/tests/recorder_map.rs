#![allow(clippy::expect_used)]

//! CPU-only checks on the rows used to join recorder work to encoder intervals.
use std::collections::HashMap;

use ash::vk::{self, Handle};

use super::{Map, Pass, Ready, Row, Window, stamp};
use crate::services::platform::render::requests::{AT, RED, SIDE, draw};
use crate::services::renderer::request::StageTrace;

fn window() -> Window {
    Window::parse("340:16:1:/run/map:one").expect("window")
}

fn map() -> Map {
    Map::new(&window()).expect("buffer")
}

#[test]
fn bounded_request_and_delay() {
    for bad in [
        "",
        "340:2:1",
        "340:0:1:/run/map",
        "340:2:0:/run/map",
        "340:2:1:relative",
        "340:2:256:/run/map",
        "340:256:1:/run/map",
        "-1:2:1:/run/map",
        "nan:2:1:/run/map",
    ] {
        assert!(Window::parse(bad).is_none(), "{bad}");
    }
    let w = window();
    assert_eq!(w.path.to_str(), Some("/run/map:one"));
    assert_eq!(w.ready(339_999_999_999), 0);
    assert_eq!(w.ready(w.first), 340_000_000_000);
    assert_eq!(w.end, 356_000_000_000);
    assert!(w.rows * size_of::<Row>() <= 1 << 20);
    assert!(Ready::new(0).is_none());
    assert_eq!(stamp(&Pass::default()), 0);
}

#[test]
fn continued_draws_have_separate_readiness_and_pixel_identity() {
    let mut m = map();
    let mut request = draw((AT, SIDE), RED, SIDE);
    let targets = HashMap::new();
    let buffer = vk::CommandBuffer::from_raw(123);
    // The second request was ready before the recorder started the first.
    let ready = [m.now(), m.now()];
    for (i, at) in ready.into_iter().enumerate() {
        m.job = [at, m.now(), 31];
        m.entered = m.now();
        if i == 0 {
            m.batch(buffer);
            m.prepare(&request, &targets);
            m.open(m.now(), request.extent);
        } else {
            let pixel = request.pixel.as_mut().expect("pixel");
            pixel.spirv = vec![1, 2, 3].into();
            pixel.trace = Some(StageTrace {
                hash: 0x1234,
                user: Vec::new(),
            });
        }
        m.draw(m.now(), &request);
        assert!(!m.end_job(true, u64::MAX));
    }
    m.close(m.now());
    m.prepare(&request, &targets);
    m.open(m.now(), request.extent);
    request.pixel = None;
    m.draw(m.now(), &request);
    m.close(m.now());
    m.batch(buffer); // Same handle reused, distinct batch.
    let draws: Vec<_> = m.rows.iter().filter(|row| row.0 == 'D').collect();
    assert_eq!(draws.len(), 3);
    assert_eq!(draws.iter().map(|r| r.2).collect::<Vec<_>>(), [1, 1, 2]);
    let (first, last) = (draws[0].3, draws[1].3);
    assert_eq!([first[0], last[0]], ready);
    assert!(last[0] <= first[1] && first[4] <= last[1]);
    assert!(last[..5].is_sorted());
    assert_ne!(first[5], last[5]);
    assert_eq!(&first[7..], &[0, 0, 31]);
    assert_eq!(&last[6..], &[3, 0x1234, 1, 31]);
    assert_eq!(
        &draws[2].3[..3],
        &[0; 3],
        "no stale readiness on a direct draw"
    );
    assert_eq!(&draws[2].3[5..], &[0; 5]);
    let batches: Vec<_> = m.rows.iter().filter(|row| row.0 == 'B').collect();
    assert_eq!((batches[0].1, batches[1].1, batches[1].2), (1, 2, 0));
    assert_eq!(batches[0].3[1], batches[1].3[1]);
    let kinds: String = m.rows.iter().map(|row| row.0).collect();
    assert_eq!(kinds, "SBAPDDEAPDESB");
}

#[test]
fn failed_job_marks_a_partial_pass_before_sealing() {
    let mut m = map();
    m.job = [1, 2, 33];
    m.entered = 3;
    m.pass = 7;
    assert!(m.end_job(false, 0));
    assert_eq!(m.job, [0; 3]);
    let Row(kind, _, pass, fields) = &m.rows[0];
    assert_eq!((*kind, *pass), ('X', 7));
    assert_eq!(&fields[..3], &[1, 2, 3]);
    assert_eq!(fields[4], 33);
}

#[test]
fn actual_region_is_not_the_attachment_size_and_replacement_resets_writes() {
    let mut m = map();
    let target = draw((AT, SIDE), RED, SIDE).colors[0].target;
    let extent = vk::Extent3D::default().width(31).height(17).depth(1);
    let layers = vk::ImageSubresourceLayers::default().aspect_mask(vk::ImageAspectFlags::DEPTH);
    let region = vk::ImageCopy::default()
        .extent(extent)
        .src_subresource(layers);
    m.attachment(0, &target, 8, 11);
    m.region([100, 101], AT, 8, 11, &region);
    m.attachment(0, &target, 9, 0);
    assert_eq!(&m.rows[0].3[..4], &[0, AT, 8, 11]);
    assert_eq!(&m.rows[1].3[..8], &[100, 101, AT, 8, 11, 31, 17, 2]);
    assert_eq!(&m.rows[2].3[..4], &[0, AT, 9, 0]);
}

#[test]
fn overflow_keeps_prefix_and_reports_losses_and_clock_brackets() {
    let mut m = map();
    m.limit = 2;
    m.sync();
    m.close(m.now()); // A pass already open at activation is not a whole pass.
    for _ in 0..100 {
        m.sync();
    }
    let [before, unix, after, ..] = m.rows[0].3;
    assert!(before <= after && unix > 0);
    let mut text = Vec::new();
    m.write(&mut text).expect("write");
    let output = String::from_utf8(text).expect("text");
    assert_eq!(output.lines().count(), 4);
    assert!(output.contains("\nE 0 0 "));
    assert!(output.ends_with("end 2 lost 100\n"));
    assert!(m.write(&mut [0; 1][..]).is_err());
}
