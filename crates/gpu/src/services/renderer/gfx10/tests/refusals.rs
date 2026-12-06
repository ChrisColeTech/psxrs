//! What a draw is refused for, and that the reason names the register and its value.

use super::scene::words::*;
use super::scene::{SOLID_AT, and, build, build_with, colored, refused};

#[test]
fn what_is_not_built_is_refused_with_its_register_and_value() {
    for (more, parts) in [
        (context(0x1b7, &[5]), ["0x1b7", "0x5"]),
        (config(0x24b, 1), ["user-config register 0x24b", "0x1"]),
        (shader(0x48, &[7]), ["shader register 0x48", "0x7"]),
        (config(0x242, 5), ["primitive type 5", "0x242"]),
        (context(0x29b, &[2]), ["0x29b", "0x2, not 0x3"]),
        (context(0x31c, &[0x1000_8028]), ["0x31c", "0x10008028"]),
        (
            context(0x31c, &[0x8428]),
            ["number type 4", "data format 10"],
        ),
        (context(0x3b8, &[0x4dc4_0000]), ["0x3b8", "0x4dc40000"]),
        (context(0x31b, &[1 << 13]), ["0x31b", "0x2000"]),
        (context(0x8e, &[7, 0xf]), ["0x7", "0x8e"]),
        (context(0x206, &[0x3f]), ["0x206", "0x3f"]),
        (context(0x83, &[0xfffe]), ["clip rectangles", "0xfffe"]),
        (context(0x203, &[0x90]), ["0x203", "0x90"]),
        (context(0x2d5, &[0x0240_2000]), ["wave", ""]),
        (context(0x80, &[4]), ["window offset", "0x4"]),
        (shader(0x80, &[9]), ["no footer", "00000009"]),
    ] {
        refused(&and(colored(), more), &parts);
    }
}

/// GTA VI's loading draws a triangle strip (type 6) after its first screen: it is drawn as one,
/// with a list's output primitive (2); with a rectangle's (3) it is refused.
#[test]
fn a_triangle_strip_is_drawn_as_a_strip() {
    let strip = and(and(colored(), config(0x242, 6)), context(0x29b, &[2]));
    let made = build(&strip).expect("a request").expect("pixels");
    assert_eq!(
        made.request.topology,
        ash::vk::PrimitiveTopology::TRIANGLE_STRIP
    );
    assert!(made.request.geometry.is_none(), "no rectangle stage");
    refused(
        &and(colored(), config(0x242, 6)),
        &["0x29b", "0x3, not 0x2"],
    );
}

/// GTA VI blends into a new target whose DCC keys a fast clear filled: it starts as the clear's
/// colour (0x20: the register's texel; 0x80: white, alpha 0). Mixed or uncompressed keys, or
/// no keys, are refused by name.
#[test]
fn a_new_target_with_cleared_dcc_keys_starts_as_the_clear() {
    let keys = 0x4000_u64;
    let dcc = vec![
        context(0x31c, &[0x1000_8028]),
        context(0x325, &[(keys >> 8) as u32]),
    ];
    let blend = vec![
        context(0x1e0, &[1 << 30 | 1]),
        context(0x323, &[0xff00_0000]),
    ];
    let draw = [colored(), dcc, blend.clone()].concat();
    let start = |key: &[u8]| {
        let bytes: Vec<u8> = key.iter().copied().cycle().take(0x1000).collect();
        let made = build_with(&draw, keys, &bytes);
        made.map(|made| {
            made.expect("a draw")
                .request
                .first_color()
                .and_then(|it| it.start)
        })
    };
    assert_eq!(start(&[0x20]), Ok(Some([0.0, 0.0, 0.0, 1.0])));
    assert_eq!(start(&[0x80]), Ok(Some([1.0, 1.0, 1.0, 0.0])));
    assert!(
        start(&[0x20, 0])
            .expect_err("mixed")
            .contains("not one clear code")
    );
    assert!(start(&[0xff]).expect_err("0xff").contains("uncompressed"));
    refused(
        &and(colored(), blend[0].clone()),
        &["nothing was drawn there"],
    );
    let plain = build(&colored()).expect("a request").expect("pixels");
    assert_eq!(plain.request.first_color().and_then(|it| it.start), None);
}

/// GTA VI's targets have DCC keys (`CB_COLOR0_INFO` bit 28). The device's image holds the
/// texels; the keys are memory the target covers, 4 KiB for each 512 x 512 texels.
#[test]
fn a_colour_target_with_dcc_keys_covers_them() {
    let keys = 0x1_8200_0000_u64;
    let base = context(0x325, &[(keys >> 8) as u32]);
    let packets = and(and(colored(), context(0x31c, &[0x1000_8028])), base);
    let made = build(&packets).expect("built").expect("a draw");
    let [target] = made.targets.as_slice() else {
        panic!("one target")
    };
    assert_eq!(target.layout.htile, keys);
    let mut rendered = crate::model::gfx10::surfaces::Rendered::default();
    rendered.add(*target);
    let refused = rendered
        .check_memory(keys + 0xfff, 1)
        .expect_err("in the keys");
    assert!(refused.contains("render target"), "{refused}");
    assert!(
        rendered.check_memory(keys + 0x1000, 4).is_ok(),
        "one block for 128 x 64"
    );
    assert!(target.htile().is_none(), "no HTILE");
}

/// The pixel program's wave size is in a register whose value after a clear isn't settled. A
/// draw that runs the program needs it. Nothing here reads the other unsettled registers.
#[test]
fn only_a_draw_that_reads_an_unsettled_register_is_refused() {
    let mut bound = colored();
    bound[2] = shader(8, &[(SOLID_AT >> 8) as u32, 0]);
    let rest = [
        shader(6, &[2]),
        shader(0xa, &[0x022c_0000, 8]),
        context(0x1b3, &[2, 2]),
        context(0x1b8, &[0x0100_0000]),
        context(0x1c4, &[0, 4]),
        context(0x203, &[0x10]),
    ];
    let packets = and(bound, rest.concat());
    refused(&packets, &["context register 0x1b6", "not settled"]);
    let settled = and(packets, context(0x1b6, &[0]));
    assert!(build(&settled).is_ok());
}

/// GTA VI's first draw after its story load sets `VGT_GS_MAX_VERT_OUT` (0x2ce) to 0x80, the
/// geometry program's vertex limit. With the pass-through stages it limits nothing; a geometry
/// stage (`GS_EN`) is refused by its stages register.
#[test]
fn a_geometry_vertex_limit_changes_nothing_without_a_geometry_stage() {
    let limited = and(colored(), context(0x2ce, &[0x80]));
    let made = build(&limited).expect("built").expect("a draw");
    let plain = build(&colored()).expect("built").expect("a draw");
    assert_eq!(made.request.topology, plain.request.topology);
    assert_eq!(made.targets.len(), plain.targets.len());
    let geometry = and(limited, context(0x2d5, &[0x0200_2020]));
    refused(&geometry, &["VGT_SHADER_STAGES_EN", "0x2002020"]);
}

/// GTA VI draws point lists (type 1) after its story load: one pixel a point, with the point
/// list output primitive (0) or the triangle strip (2). Another output primitive, a point size
/// the program gives, or any size but a clear's is refused.
#[test]
fn a_point_list_is_drawn_one_pixel_a_point() {
    for output in [0, 2] {
        let points = and(and(colored(), config(0x242, 1)), context(0x29b, &[output]));
        let made = build(&points).expect("a request").expect("pixels");
        let topology = made.request.topology;
        assert_eq!(topology, ash::vk::PrimitiveTopology::POINT_LIST);
        assert!(made.request.geometry.is_none(), "no rectangle stage");
    }
    refused(
        &and(colored(), config(0x242, 1)),
        &["0x29b is 0x3", "not 0x0"],
    );
    let points = and(and(colored(), config(0x242, 1)), context(0x29b, &[0]));
    let sized = and(points.clone(), context(0x207, &[1 << 16]));
    refused(&sized, &["sized by the vertex program", "0x207"]);
    let larger = and(points, context(0x280, &[0x0010_0010]));
    refused(&larger, &["context register 0x280 set to 0x100010"]);
}

/// A pixel input's attribute is its low five bits; `FLAT_SHADE` (0x400) only where the program
/// reads the input flat (GTA VI's `v_interp_mov_f32`), and nothing else past them.
#[test]
fn a_pixel_input_is_routed_flat_only_when_read_flat() {
    use super::super::programs::route;
    assert_eq!(route(0x3, false), Some(3));
    assert_eq!(route(0x403, true), Some(3));
    assert_eq!(route(0x403, false), None, "flat-shaded but interpolated");
    assert_eq!(route(0x23, true), None, "bit 5");
}

/// A rectangle list is drawn with no culling, whatever `PA_SU_SC_MODE_CNTL` asks (GTA VI's
/// value, back faces culled). It once was refused.
#[test]
fn a_rectangle_list_is_never_culled() {
    let made = build(&and(colored(), context(0x205, &[0x100_024a]))).expect("built");
    let raster = made.expect("a draw").request.raster;
    assert!(!raster.cull_front && !raster.cull_back);
}
