use crate::constants::actions::{BASE_DPI, HELP_HEIGHT, HELP_WIDTH};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Rect {
    pub fn width(self) -> i32 {
        (self.right - self.left).max(1)
    }
    pub fn height(self) -> i32 {
        (self.bottom - self.top).max(1)
    }
}

pub fn scaled(value: i32, dpi: u32) -> i32 {
    (i64::from(value) * i64::from(dpi.max(1)) / i64::from(BASE_DPI)).clamp(1, i64::from(i32::MAX))
        as i32
}

/// Nonclient dimensions combine AdjustWindowRectExForDpi and the separate scrollbar metric.
pub fn preferred(dpi: u32, nonclient: (i32, i32)) -> (i32, i32) {
    (
        scaled(HELP_WIDTH, dpi).saturating_add(nonclient.0),
        scaled(HELP_HEIGHT, dpi).saturating_add(nonclient.1),
    )
}

/// Keep the entire outer window in the actual monitor work area, including negative origins.
pub fn place(anchor: Rect, work: Rect, preferred: (i32, i32)) -> Rect {
    let width = preferred.0.clamp(1, work.width());
    let height = preferred.1.clamp(1, work.height());
    let left = (anchor.left + (anchor.width() - width) / 2).clamp(work.left, work.right - width);
    let top = (anchor.top + (anchor.height() - height) / 2).clamp(work.top, work.bottom - height);
    Rect {
        left,
        top,
        right: left + width,
        bottom: top + height,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Scroll {
    pub extent: i32,
    pub page: i32,
    pub position: i32,
}

impl Scroll {
    pub fn new(extent: i32, page: i32, position: i32) -> Self {
        let (extent, page) = (extent.max(1), page.max(1));
        Self {
            extent,
            page,
            position: position.clamp(0, (extent - page).max(0)),
        }
    }
    pub fn moved(self, delta: i32) -> Self {
        Self::new(self.extent, self.page, self.position.saturating_add(delta))
    }
    pub fn end(self) -> Self {
        Self::new(self.extent, self.page, self.extent)
    }
}
