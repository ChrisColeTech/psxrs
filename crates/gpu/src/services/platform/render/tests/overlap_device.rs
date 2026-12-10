//! One opt-in headless fixture. No window, title, or timing acceptance.
use super::requests::{AT, RED, SIDE, device, draw};
use crate::services::flushes::Flush;
use crate::services::platform::resources::RECORDED;
use crate::services::renderer::request::StreamBytes;
use ash::vk;

#[test]
fn overlap_device_pixels_barriers_slots_and_reuse() {
    if std::env::var_os("PSXRS_VULKAN").is_none() {
        return;
    }
    let (_cancel, deadline) = std::sync::mpsc::channel::<()>();
    std::thread::spawn(move || {
        if matches!(
            deadline.recv_timeout(std::time::Duration::from_secs(60)),
            Err(std::sync::mpsc::RecvTimeoutError::Timeout)
        ) {
            eprintln!("overlap fixture exceeded 60 seconds");
            std::process::exit(98);
        }
    });
    let Some(mut overlapped) = device() else {
        return;
    };
    let mut synchronous = device().unwrap();
    let colors = [RED, [0.0, 1.0, 0.0, 1.0], [0.0, 0.0, 1.0, 1.0]];
    let requests: Vec<_> = colors
        .into_iter()
        .enumerate()
        .map(|(index, color)| {
            let mut request = draw((AT, SIDE), color, SIDE - index as u32 * 8);
            request.indices = Some((
                StreamBytes::Read(
                    [0u16, 1, 2]
                        .into_iter()
                        .flat_map(u16::to_le_bytes)
                        .collect(),
                ),
                vk::IndexType::UINT16,
            ));
            request
        })
        .collect();
    let mut warmed: Option<(u64, u64, usize)> = None;
    for scene in 0..24 {
        RECORDED.with_borrow_mut(Vec::clear);
        for index in 0..40 {
            synchronous
                .record(&requests[(scene + index) % requests.len()])
                .unwrap();
            if index % 8 == 7 {
                synchronous.finish(Flush::EndOfPipe).unwrap();
            }
        }
        let baseline = synchronous.read_target(AT, SIDE, SIDE).unwrap().unwrap();
        let barriers = RECORDED.with_borrow_mut(std::mem::take);
        let mut late_proof = None;
        for index in 0..40 {
            overlapped
                .record_overlapped(&requests[(scene + index) % requests.len()])
                .unwrap();
            if index % 8 == 7 {
                let done = overlapped.send(Flush::EndOfPipe).unwrap();
                if late_proof.is_none() {
                    late_proof = done;
                }
            }
        }
        // First generation's proof remains valid after both slots have rotated again.
        late_proof.unwrap().wait().unwrap();
        let actual = overlapped.read_target(AT, SIDE, SIDE).unwrap().unwrap();
        assert_eq!(actual, baseline, "scene {scene}");
        let actual_barriers = RECORDED.with_borrow_mut(std::mem::take);
        let shape = |rows: Vec<crate::services::platform::resources::Recorded>| {
            rows.into_iter()
                .map(|row| (row.layouts, row.access, row.stages))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            shape(actual_barriers),
            shape(barriers),
            "barriers scene {scene}"
        );
        // A slot is made only when none is free (W3), so up to `SLOTS` may be made, each once,
        // and none is freed: after the warmup, at most the slots not made yet are new.
        let counts = overlapped.overlap_counts();
        if let Some(warmed) = warmed {
            let (sets, freed, memory) = counts;
            let most = crate::constants::overlap::SLOTS as u64;
            assert_eq!(freed, 0, "a slot freed after warmup");
            assert!(
                sets <= most && memory <= most as usize,
                "allocation after warmup"
            );
            assert!(sets >= warmed.0 && memory >= warmed.2);
        } else {
            warmed = Some(counts);
        }
    }
    assert_eq!(
        overlapped.draw_counting(&requests[0]).unwrap(),
        Some(u64::from(SIDE * SIDE))
    );
}
