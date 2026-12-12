use super::super::{Arrangement, Order, Surface, TileMode};

/// A 2D thin surface of four-byte texels: macro tiles, every pipe and bank.
fn surface(side: u32, levels: u32) -> Surface {
    Surface {
        mode: TileMode {
            arrangement: Arrangement::Macro { split: None },
            order: Order::Thin,
        },
        element_bytes: 4,
        block: 1,
        width: side,
        height: side,
        pitch: side,
        depth: 1,
        layers: 1,
        levels,
        padded: true,
    }
}

/// Every element in turn, as the reading on one thread did.
fn one_at_a_time(surface: &Surface, bytes: &[u8], level: usize, swizzle: u32) -> Vec<u8> {
    let layout = surface.layout().expect("layout");
    let level = &layout.levels[level];
    let mut out = Vec::new();
    for slice in 0..level.slices {
        for y in 0..level.rows {
            for x in 0..level.columns {
                let at = level.offset + surface.element_offset(level, [x, y, slice], swizzle);
                out.extend_from_slice(&bytes[at as usize..at as usize + 4]);
            }
        }
    }
    out
}

fn memory(bytes: u64) -> Vec<u8> {
    (0..bytes as usize)
        .map(|index| ((index * 31) ^ (index >> 9)) as u8)
        .collect()
}

#[test]
fn a_large_level_read_in_bands_is_the_one_thread_read() {
    // 2048 x 2048 x 4 bytes is 16 MiB: four bands at least.
    let surface = surface(2048, 2);
    let layout = surface.layout().expect("layout");
    let bytes = memory(layout.bytes);
    for (index, level) in layout.levels.iter().enumerate() {
        let found = surface.read_elements(&bytes, level, 5).expect("read");
        assert_eq!(
            found,
            one_at_a_time(&surface, &bytes, index, 5),
            "level {index}"
        );
    }
}

#[test]
fn bytes_too_short_for_an_element_are_refused_by_name() {
    let surface = surface(2048, 1);
    let layout = surface.layout().expect("layout");
    let bytes = memory(layout.bytes / 2);
    let error = surface.read_elements(&bytes, &layout.levels[0], 0);
    let text = format!("{:?}", error.expect_err("short"));
    assert!(text.contains("past its end"), "{text}");
}
