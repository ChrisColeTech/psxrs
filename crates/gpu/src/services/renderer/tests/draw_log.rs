use ash::vk;

use super::{log, vertices};
use crate::constants::DRAW_LOG_ENV;
use crate::services::renderer::request::VertexStream;

/// Set for the process that the test below starts.
const CHILD: &str = "PSXRS_TEST_DRAW_LOG_CHILD";

/// PS4 and PS5 draws both call `log`. It prints **every** draw when the switch is on, whatever
/// its value, and none without it. Each case has a process of its own, because the switch is
/// read once.
#[test]
fn the_switch_prints_every_draw() {
    if std::env::var_os(CHILD).is_some() {
        return (0..3).for_each(|_| log(None));
    }
    for (setting, expected) in [(None, 0), (Some("1"), 3), (Some(""), 3)] {
        let mut child = std::process::Command::new(std::env::current_exe().expect("this test"));
        let name = "services::renderer::draw_log::tests::the_switch_prints_every_draw";
        child.args([name, "--exact", "--nocapture"]);
        child.env(CHILD, "1").env_remove(DRAW_LOG_ENV);
        child.envs(setting.map(|value| (DRAW_LOG_ENV, value)));
        let output = child.output().expect("a process");
        assert!(output.status.success(), "{output:?}");
        let shown = String::from_utf8_lossy(&output.stderr);
        let lines = shown.matches("draw log: nothing").count();
        assert_eq!(lines, expected, "{setting:?}: {shown}");
    }
}

fn stream(stride: u32, offset: u32, values: &[f32]) -> VertexStream {
    VertexStream {
        location: 2,
        format: vk::Format::R32G32_SFLOAT,
        stride,
        offset,
        per_instance: false,
        bytes: values
            .iter()
            .flat_map(|v| v.to_le_bytes())
            .collect::<Vec<u8>>()
            .into(),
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
