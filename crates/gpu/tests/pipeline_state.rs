#![allow(clippy::expect_used)]

use gpu::Registers;
use gpu::model::draw_state::{color_target, stage_program};
use gpu::model::pipeline_state::{Scissor, blend, depth_test, raster, scissor, viewport};

fn registers(writes: &[(u32, &[u32])]) -> Registers {
    let mut registers = Registers::new().expect("registers");
    for (first, values) in writes {
        registers.write(*first, values).expect("write");
    }
    registers
}

/// A 1920 x 1080 y-up viewport: the rectangle is offset - scale to offset + scale, and the
/// depth range follows the clip space.
#[test]
fn the_viewport_is_offset_plus_and_minus_scale() {
    let floats = [960.0f32, 960.0, -540.0, 540.0, 0.5, 0.5].map(f32::to_bits);
    let state = registers(&[(0xa10f, &floats), (0xa206, &[0x3f]), (0xa204, &[1 << 19])]);
    let found = viewport(&state).expect("viewport");
    assert_eq!((found.x, found.y), (0.0, 1080.0));
    assert_eq!((found.width, found.height), (1920.0, -1080.0));
    assert_eq!((found.min_depth, found.max_depth), (0.5, 1.0));
    let state = registers(&[(0xa10f, &floats), (0xa206, &[0x3f]), (0xa204, &[0])]);
    let found = viewport(&state).expect("viewport");
    assert_eq!((found.min_depth, found.max_depth), (0.0, 1.0), "-w to w");
    assert_eq!(viewport(&registers(&[])), None, "no x scale, no viewport");
}

/// The scissor is the intersection of the screen, window and generic rectangles, and of the
/// viewport's own only when the mode word enables it.
#[test]
fn scissors_intersect() {
    let rectangle =
        |left: u32, top: u32, right: u32, bottom: u32| [left | top << 16, right | bottom << 16];
    let screen = rectangle(0, 0, 1920, 1080);
    let generic = rectangle(100, 50, 4000, 900);
    let own = rectangle(200, 60, 300, 400);
    let mut writes: Vec<(u32, &[u32])> =
        vec![(0xa00c, &screen), (0xa090, &generic), (0xa094, &own)];
    let found = scissor(&registers(&writes));
    let expected = Scissor {
        left: 100,
        top: 50,
        right: 1920,
        bottom: 900,
    };
    assert_eq!(found, expected);
    writes.push((0xa292, &[2]));
    let found = scissor(&registers(&writes));
    assert_eq!(
        (found.left, found.top, found.right, found.bottom),
        (200, 60, 300, 400)
    );
}

/// Cull, winding, blend and depth fields, a bound target and a bound program.
#[test]
fn state_words_decode_into_fields() {
    let blend_word = 4 | 5 << 8 | 1 << 16 | 1 << 29 | 1 << 30;
    let target = [0x22_0000, 239, 8159, 0, 10 << 2 | 6 << 8 | 1 << 11, 14];
    let program = [0x12_3456, 0, 0, 3 << 1, 7, 8, 9];
    let state = registers(&[
        (0xa205, &[2 | 4]),
        (0xc242, &[17]),
        (0xa1e0, &[blend_word]),
        (0xa08e, &[0x7]),
        (0xa200, &[2 | 4 | 3 << 4]),
        (0xa318, &target),
        (0x2c48, &program),
    ]);
    let found = raster(&state);
    assert!(found.cull_back && !found.cull_front && found.front_clockwise);
    assert!(found.clip_disabled, "a rectangle list is not clipped");
    assert_eq!(found.polygon_mode, 2);
    let found = blend(&state, 0);
    assert!(found.enabled);
    assert_eq!((found.color, found.alpha), ((4, 0, 5), (1, 0, 0)));
    assert_eq!(found.write_mask, 7);
    let found = depth_test(&state);
    assert!(found.test && found.write && !found.stencil);
    assert_eq!(found.compare, 3);
    let found = color_target(&state, 0).expect("target");
    assert_eq!(
        (found.address, found.pitch, found.height),
        (0x2200_0000, 1920, 272)
    );
    assert_eq!(
        (found.format, found.number_type, found.component_swap),
        (10, 6, 1)
    );
    assert_eq!(found.tile_mode, Some(14));
    assert_eq!(color_target(&state, 1), None);
    let found = stage_program(&state, 0x2c48);
    assert_eq!(
        (found.address, found.user_data),
        (0x1234_5600, vec![7, 8, 9])
    );
}
