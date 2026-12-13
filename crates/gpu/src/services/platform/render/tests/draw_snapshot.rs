use super::{Bound, INPUTS, StreamBytes, describe, fetch};
use crate::services::platform::render::requests::draw;
use crate::services::renderer::request::VertexStream;
use ash::vk;

#[test]
fn only_the_explicit_probe_requests_a_snapshot() {
    let request = draw((0x1000, 8), [0.0; 4], 8);
    let enabled = std::env::var("PSXRS_DIAG_FLIGHT").as_deref() == Ok("1");
    let snapshot = super::prepare(&request, false).unwrap();
    assert_eq!(snapshot.is_some(), enabled);
    if let Some(snapshot) = snapshot {
        assert!(
            snapshot.contains("lowered reach Some((0, 2))"),
            "{snapshot}"
        );
    }
}

#[test]
fn rebased_indices_check_the_last_byte_and_distinguish_robust_fetches() {
    let mut request = draw((0x1000, 8), [0.0; 4], 8);
    request.vertex_offset = -4;
    request.indices = Some((vec![4, 0, 6, 0, 5, 0].into(), vk::IndexType::UINT16));
    let stream = VertexStream {
        location: 2,
        format: vk::Format::R32G32B32A32_SFLOAT,
        stride: 20,
        offset: 4,
        per_instance: false,
        bytes: vec![0; 60].into(),
    };
    request.streams.push(stream);
    assert_eq!(fetch::ends(&request), Some((0, 2)));
    assert!(describe(&request, false).unwrap().contains("inside"));
    request.streams[0].bytes = vec![0; 59].into();
    let error = describe(&request, false).unwrap_err().to_string();
    assert!(error.contains("[4,60) of 59"), "{error}");
    assert!(describe(&request, true).unwrap().contains("robust-outside"));
    request.streams[0].per_instance = true;
    request.instances = 2;
    assert!(describe(&request, false).is_ok());
    request.instances = 3;
    assert!(describe(&request, false).is_err());
    request.streams[0].stride = 0;
    assert!(describe(&request, false).is_ok());
}

#[test]
fn wide_indices_use_signed_rebasing_and_the_scan_has_a_ceiling() {
    let mut request = draw((0x1000, 8), [0.0; 4], 8);
    request.vertex_offset = -1;
    let bytes = [0, u32::MAX, 1]
        .into_iter()
        .flat_map(u32::to_le_bytes)
        .collect::<Vec<_>>();
    request.indices = Some((bytes.into(), vk::IndexType::UINT32));
    assert_eq!(fetch::ends(&request), Some((-1, 4294967294)));
    request.count = 65537;
    request.indices = Some((vec![0; 65537 * 4].into(), vk::IndexType::UINT32));
    assert_eq!(fetch::ends(&request), None);
}

#[test]
fn snapshots_bound_the_number_of_inputs_and_keep_only_fingerprints() {
    let mut request = draw((0x1000, 8), [0.0; 4], 8);
    let bytes = StreamBytes::Kept(vec![7; 65536].into());
    for i in 0..64 {
        request
            .vertex
            .bound
            .push((i, Bound::Storage(bytes.clone())));
    }
    let before = describe(&request, false).unwrap();
    assert_eq!(before.matches("storage kept 65536").count(), INPUTS);
    let mut changed = bytes.to_vec();
    changed[65535] = 9;
    request.vertex.bound[2].1 = Bound::Storage(StreamBytes::Kept(changed.into()));
    assert_ne!(before, describe(&request, false).unwrap());
}
