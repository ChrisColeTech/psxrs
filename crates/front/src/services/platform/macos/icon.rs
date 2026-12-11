//! The window's icon: the decoded BGRA pixels cross the adapter's C ABI as a CGImage, then an
//! NSImage for the dock and the panel (docs/13 §4.4). The macOS backend has no GDI HICON path.

use super::adapter::Window;
use crate::services::icon::Image;

pub fn set(window: &Window, image: &Image) -> Result<(), String> {
    window.set_icon(&image.bgra, image.width, image.height)
}
