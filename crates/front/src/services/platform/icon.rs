use std::ptr;

use windows_sys::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateBitmap, CreateDIBSection, DIB_RGB_COLORS,
    DeleteObject,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{CreateIconIndirect, HICON, ICONINFO};

use crate::services::icon::Image;

pub fn create(image: &Image) -> Result<HICON, String> {
    let info = bitmap_info(image);
    let mut pixels = ptr::null_mut();
    // SAFETY: info describes a 32-bit DIB of image's checked decoded dimensions; pixels is returned
    // by GDI and remains valid until color is deleted below.
    let color = unsafe {
        CreateDIBSection(
            ptr::null_mut(),
            &info,
            DIB_RGB_COLORS,
            &mut pixels,
            ptr::null_mut(),
            0,
        )
    };
    if color.is_null() || pixels.is_null() {
        return Err(crate::constants::window::WINDOW_ERROR.to_string());
    }
    // SAFETY: the DIB allocation is width * height * 4 bytes, exactly image.bgra.len().
    unsafe { ptr::copy_nonoverlapping(image.bgra.as_ptr(), pixels.cast(), image.bgra.len()) };
    // SAFETY: null bits creates a zeroed one-bit mask of the supplied dimensions.
    let mask = unsafe { CreateBitmap(image.width as i32, image.height as i32, 1, 1, ptr::null()) };
    let icon_info = ICONINFO {
        fIcon: 1,
        xHotspot: 0,
        yHotspot: 0,
        hbmMask: mask,
        hbmColor: color,
    };
    // SAFETY: both bitmaps are live and match the requested icon dimensions.
    let icon = unsafe { CreateIconIndirect(&icon_info) };
    // SAFETY: CreateIconIndirect copies the bitmap data; these handles are no longer needed.
    unsafe {
        DeleteObject(color);
        if !mask.is_null() {
            DeleteObject(mask);
        }
    }
    if icon.is_null() {
        Err(crate::constants::window::WINDOW_ERROR.to_string())
    } else {
        Ok(icon)
    }
}

pub fn bitmap_info(image: &Image) -> BITMAPINFO {
    BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: image.width as i32,
            biHeight: -(image.height as i32),
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB,
            biSizeImage: image.bgra.len() as u32,
            biXPelsPerMeter: 0,
            biYPelsPerMeter: 0,
            biClrUsed: 0,
            biClrImportant: 0,
        },
        bmiColors: [Default::default()],
    }
}
