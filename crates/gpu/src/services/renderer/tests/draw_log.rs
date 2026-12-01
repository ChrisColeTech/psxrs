use ash::vk;

use super::vertices;
use crate::services::renderer::request::VertexStream;

fn stream(stride: u32, offset: u32, values: &[f32]) -> VertexStream {
    VertexStream {
        location: 2,
        format: vk::Format::R32G32_SFLOAT,
        stride,
        offset,
        per_instance: false,
        bytes: values.iter().flat_map(|v| v.to_le_bytes()).collect(),
    }
}

/// Each vertex is shown from its attribute's place in the record; no more than the first few
/// are, and one past the stream's end is left out.
#[test]
fn a_streams_first_vertices_are_shown_from_their_place() {
    let short = stream(12, 4, &[9.0, 1.0, 2.5, 9.0, 3.0, -4.0]);
    assert_eq!(
        vertices(&short),
        "2: R32G32_SFLOAT stride 12 offset 4 (1 2.5 9 3) (3 -4)"
    );
    let long = stream(4, 0, &[0.0; 100]);
    assert_eq!(vertices(&long).matches('(').count(), 6);
    // The one element of a stream without a stride is every vertex's.
    let constant = vertices(&stream(0, 0, &[7.0]));
    assert!(constant.ends_with("(7) (7) (7) (7) (7) (7)"), "{constant}");
}
