use super::render;
use crate::constants::actions::HELP_TEXT;
use crate::services::platform::canvas;
use windows_sys::Win32::Foundation::RECT;

#[test]
fn measured_help_scrolls_to_its_complete_bottom_in_cpu_bitmaps_at_300_percent() {
    for (width, dpi) in [(660, 96), (1200, 192), (600, 288), (1980, 288)] {
        let height = 240;
        let viewport = RECT {
            left: 0,
            top: 0,
            right: width,
            bottom: height,
        };
        let mut extent = 0;
        canvas::draw(1, 1, |dc| {
            extent = render(dc, viewport, dpi, HELP_TEXT, 0, false);
        })
        .expect("measurement bitmap");
        assert!(extent > height);
        let whole = RECT {
            bottom: extent,
            ..viewport
        };
        let full = canvas::draw(width, extent, |dc| {
            assert_eq!(render(dc, whole, dpi, HELP_TEXT, 0, true), extent);
        })
        .expect("complete content bitmap");
        for offset in [0, (extent - height) / 2, extent - height] {
            let page = canvas::draw(width, height, |dc| {
                assert_eq!(render(dc, viewport, dpi, HELP_TEXT, offset, true), extent);
            })
            .expect("scrolled viewport, same renderer used by paint and print");
            let start = (offset * width * 4) as usize;
            assert_eq!(
                page.bgra,
                full.bgra[start..start + page.bgra.len()],
                "width={width}, dpi={dpi}, offset={offset}"
            );
            assert!(
                page.bgra
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .any(|pixel| pixel[0] < 100),
                "text is present"
            );
        }
    }
}
