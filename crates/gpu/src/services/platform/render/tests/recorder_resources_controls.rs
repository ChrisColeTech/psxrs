//! Differential controls for the optional extension, independent of the game and driver.
use super::{Bound, Held, Map, Texture, Window, map, next, request};

fn output(map: &Map) -> String {
    let mut bytes = Vec::new();
    map.write(&mut bytes).expect("write");
    String::from_utf8(bytes).expect("text")
}

#[test]
fn v1_never_observes_owners_and_v2_reports_a_truncated_pair() {
    let (mut plain, mut counted, r, h) = (map(false), map(true), request(), Held::new());
    plain.job = [1, 2, 3];
    plain.observe::<u8, u8, u8>(4, &r, true, || panic!("v1 owner read"));
    assert!(plain.counts.is_none());
    let d = plain.rows[0].3;
    assert_eq!(
        output(&plain),
        format!("recorder-map-v1 ns\nD 1 1 {d:?}\nend 1 lost 0\n")
    );
    counted.limit = 3;
    let capacity = counted.rows.capacity();
    let row = next(&mut counted, &r, h.owners());
    assert_eq!(counted.rows[0].3[..4], d[..4]);
    assert_eq!(counted.rows[0].3[5..], d[5..]);
    counted.job = [1, 2, 3];
    counted.observe(4, &r, true, || h.owners());
    assert_eq!(counted.rows.capacity(), capacity);
    let text = output(&counted);
    assert!(text.starts_with("recorder-map-v2-counts ns\nD "));
    assert!(text.contains(&format!("\nR 1 1 {row:?}\nD ")));
    assert!(text.ends_with("end 3 lost 1\n"));
}

#[test]
fn unknown_is_not_a_repeat_and_invalid_draw_breaks_the_chain() {
    let (mut m, mut r, h) = (map(true), request(), Held::new());
    next(&mut m, &r, h.owners());
    let mut owners = h.owners();
    owners.pipeline += 1;
    assert_eq!(next(&mut m, &r, owners)[0], 16);
    assert_eq!(next(&mut m, &r, h.owners())[0], 16);
    r.vertex.bound[1].0 = 5;
    assert_eq!(next(&mut m, &r, h.owners())[0], 16);
    r.vertex.bound[1].0 = 0;
    assert_eq!(next(&mut m, &r, h.owners())[0], 4);
    r.vertex.bound[1].0 = 5;
    assert_eq!(next(&mut m, &r, h.owners())[0], 0);
    let mut short = h.owners();
    short.views = &h.views[..5];
    assert_eq!(next(&mut m, &r, short)[0], 8);
    assert_eq!(next(&mut m, &r, h.owners())[0], 0);
    // Target consumes a view but not a texture. Later texture slots must stay aligned.
    r.pixel.as_mut().expect("pixel").bound[1].1 = Bound::Target(42, Texture::from_words([0; 8]));
    let images = [
        h.images[0].clone(),
        h.images[2].clone(),
        h.images[3].clone(),
        h.images[4].clone(),
    ];
    let mut mixed = h.owners();
    mixed.images = &images;
    let row = next(&mut m, &r, mixed);
    assert_eq!((row[0], row[2], row[8]), (34, 116, 1012));
}

#[test]
fn timed_rows_preserve_counts_and_loss_is_visible_even_at_the_last_word() {
    let (r, h) = (request(), Held::new());
    let mut window = Window::parse("0:1:1:/unused").expect("window");
    window.counts = true;
    window.seed = Some(31);
    let run = |limit| {
        let mut m = Map::new(&window).expect("map");
        m.limit = limit;
        m.batch = 1;
        m.pass = 1;
        let mut counts = map(true);
        for _ in 0..128 {
            m.job = [1, 2, 3];
            m.arm();
            // Intentionally omit all operations: selected T must say missing.
            m.observe(4, &r, true, || h.owners());
            m.end_job(true, u64::MAX);
            let expected = next(&mut counts, &r, h.owners());
            if m.lost != 0 {
                break;
            }
            let last = m.rows.len() - 1;
            let measured = m.rows[last].0 == 'T';
            let at = last - usize::from(measured);
            assert_eq!((m.rows[at].0, m.rows[at].3), ('R', expected));
            assert_eq!(m.rows[at - 1].0, 'D');
            if measured {
                assert_eq!(m.rows[last].3[9], 0);
            }
        }
        m
    };
    let full = run(512);
    assert!(output(&full).starts_with("recorder-map-v3-timed ns\n"));
    let limit = full.rows.iter().position(|r| r.0 == 'T').expect("sample");
    let truncated = run(limit);
    assert!(output(&truncated).ends_with(&format!("end {limit} lost 1\n")));
}

// Compare the original D callback to the same callback with the extension off/on.
// This measures map overhead only; an absent map never enters the callback.
#[test]
#[cfg(not(debug_assertions))]
fn recorder_resource_callback_cost() {
    use std::hint::black_box;
    use std::time::Instant;
    let (r, h) = (request(), Held::new());
    let mut maps = [map(false), map(false), map(true)];
    let mut samples = [Vec::new(), Vec::new(), Vec::new()];
    for round in 0..21 {
        for index in 0..3 {
            let arm = (index + round) % 3;
            let m = &mut maps[arm];
            m.rows.clear();
            let start = Instant::now();
            for _ in 0..4096 {
                let m = black_box(&mut *m);
                m.job = [1, 2, 3];
                if arm == 0 {
                    m.draw(4, black_box(&r));
                } else {
                    m.observe(4, black_box(&r), true, || black_box(&h).owners());
                }
                m.end_job(true, u64::MAX);
            }
            let ns = start.elapsed().as_nanos() as f64 / 4096.0;
            assert_eq!(m.lost, 0);
            assert_eq!(m.rows.len(), if arm == 2 { 8192 } else { 4096 });
            if round >= 3 {
                samples[arm].push(ns);
            }
        }
    }
    for (name, mut values) in ["D", "v1", "counts"].into_iter().zip(samples) {
        values.sort_by(f64::total_cmp);
        eprintln!(
            "{name} ns/draw min/median/max {}/{}/{}",
            values[0], values[9], values[17]
        );
    }
}
