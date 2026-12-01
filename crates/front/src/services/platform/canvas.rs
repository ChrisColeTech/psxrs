//! A picture in memory that GDI draws on.

use windows_sys::Win32::Graphics::Gdi::*;

use crate::model::VideoFrame;

/// The picture `paint` draws, or None when there is no memory for it. Its texels are opaque.
pub fn draw(width: i32, height: i32, paint: impl FnOnce(HDC)) -> Option<VideoFrame> {
    let (across, down) = (u32::try_from(width).ok()?, u32::try_from(height).ok()?);
    let bytes = (across as usize)
        .checked_mul(down as usize)?
        .checked_mul(4)?;
    if bytes == 0 {
        return None;
    }
    // SAFETY: the DIB has width x height four-byte texels, which are copied while it is alive
    // and GDI has finished; every object is selected back and released on each path.
    unsafe {
        let dc = CreateCompatibleDC(std::ptr::null_mut());
        if dc.is_null() {
            return None;
        }
        let mut pixels = std::ptr::null_mut();
        let info = info(width, height);
        let none = std::ptr::null_mut();
        let bitmap = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut pixels, none, 0);
        if bitmap.is_null() || pixels.is_null() {
            DeleteDC(dc);
            return None;
        }
        let previous = SelectObject(dc, bitmap);
        paint(dc);
        GdiFlush();
        let mut bgra = std::slice::from_raw_parts(pixels.cast::<u8>(), bytes).to_vec();
        SelectObject(dc, previous);
        DeleteObject(bitmap);
        DeleteDC(dc);
        for texel in bgra.as_chunks_mut::<4>().0 {
            texel[3] = 0xff;
        }
        Some(VideoFrame {
            width: across,
            height: down,
            bgra,
        })
    }
}

/// Rows from the top down, four bytes a texel.
pub fn info(width: i32, height: i32) -> BITMAPINFO {
    BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: width,
            biHeight: -height,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB,
            ..Default::default()
        },
        bmiColors: [Default::default()],
    }
}

#[cfg(test)]
#[path = "tests/canvas.rs"]
mod tests;
