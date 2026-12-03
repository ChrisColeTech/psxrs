use front::model::help_layout::{Rect, Scroll, place, preferred, scaled};

#[test]
fn dpi_outer_rectangles_are_contained_in_work_areas_with_negative_origins() {
    let owner = Rect {
        left: 567,
        top: 190,
        right: 1883,
        bottom: 937,
    };
    for dpi in [96, 144, 192, 288, 384] {
        for work in [
            Rect {
                left: 0,
                top: 0,
                right: 1920,
                bottom: 1040,
            },
            Rect {
                left: -2560,
                top: -200,
                right: 0,
                bottom: 1200,
            },
            Rect {
                left: 3000,
                top: 100,
                right: 3800,
                bottom: 680,
            },
            Rect {
                left: 0,
                top: 40,
                right: 640,
                bottom: 480,
            },
        ] {
            let nonclient = (scaled(29, dpi), scaled(35, dpi));
            let desired = preferred(dpi, nonclient);
            let placed = place(owner, work, desired);
            assert!(
                placed.left >= work.left && placed.right <= work.right,
                "{placed:?}"
            );
            assert!(
                placed.top >= work.top && placed.bottom <= work.bottom,
                "{placed:?}"
            );
            assert_eq!(placed.width(), desired.0.min(work.width()));
            assert_eq!(placed.height(), desired.1.min(work.height()));
        }
    }
}

#[test]
fn small_windows_center_and_oversized_windows_use_the_work_area_not_the_desktop() {
    let area = Rect {
        left: -1920,
        top: 40,
        right: 0,
        bottom: 1080,
    };
    let owner = Rect {
        left: -1700,
        top: 100,
        right: -700,
        bottom: 800,
    };
    assert_eq!(
        place(owner, area, (400, 300)),
        Rect {
            left: -1400,
            top: 300,
            right: -1000,
            bottom: 600
        }
    );
    assert_eq!(place(owner, area, (3000, 2000)), area);
}

#[test]
fn scrolling_reaches_every_pixel_and_clamps_after_resizing() {
    let mut view = Scroll::new(2400, 600, 0);
    let mut covered_until = view.page;
    while view.position + view.page < view.extent {
        let next = view.moved(view.page - 54);
        assert!(next.position > view.position && next.position <= covered_until);
        covered_until = next.position + next.page;
        view = next;
    }
    assert_eq!(covered_until, 2400);
    assert_eq!(view.end().position, 1800);
    assert_eq!(view.moved(i32::MIN).position, 0);
    assert_eq!(view.moved(i32::MAX).position, 1800);
    assert_eq!(Scroll::new(400, 600, 1800).position, 0);
    assert_eq!(
        scaled(18, 288),
        54,
        "readability is not traded for fitting the whole document"
    );
}
