use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::Storage::Xps::PrintWindow;
use windows_sys::Win32::UI::WindowsAndMessaging::GetClientRect;

use crate::services::capture::Frame;

pub fn grab(hwnd: HWND) -> Result<Frame, String> {
    if hwnd.is_null() {
        return Err("capture: window is not available".to_string());
    }
    // SAFETY: hwnd is the live shell window. GDI objects are selected back and released on every
    // path; the DIB remains allocated while its returned pixels are copied.
    unsafe {
        let mut rect = std::mem::zeroed();
        if GetClientRect(hwnd, &mut rect) == 0 {
            return Err("capture: GetClientRect failed".to_string());
        }
        let (width, height) = (rect.right - rect.left, rect.bottom - rect.top);
        if width <= 0 || height <= 0 {
            return Err("capture: window has no client area".to_string());
        }
        let window_dc = GetDC(hwnd);
        let memory_dc = CreateCompatibleDC(window_dc);
        let mut info: BITMAPINFO = std::mem::zeroed();
        info.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
        info.bmiHeader.biWidth = width;
        info.bmiHeader.biHeight = -height;
        info.bmiHeader.biPlanes = 1;
        info.bmiHeader.biBitCount = 32;
        info.bmiHeader.biCompression = BI_RGB;
        let mut pixels = std::ptr::null_mut();
        let bitmap = CreateDIBSection(
            window_dc,
            &info,
            DIB_RGB_COLORS,
            &mut pixels,
            std::ptr::null_mut(),
            0,
        );
        if bitmap.is_null() || pixels.is_null() {
            DeleteDC(memory_dc);
            ReleaseDC(hwnd, window_dc);
            return Err("capture: CreateDIBSection failed".to_string());
        }
        let previous = SelectObject(memory_dc, bitmap);
        let printed = PrintWindow(hwnd, memory_dc, 1 | 2) != 0;
        GdiFlush();
        let size = (width * height * 4) as usize;
        let bgra = printed.then(|| std::slice::from_raw_parts(pixels.cast::<u8>(), size).to_vec());
        SelectObject(memory_dc, previous);
        DeleteObject(bitmap);
        DeleteDC(memory_dc);
        ReleaseDC(hwnd, window_dc);
        bgra.map(|bgra| Frame {
            width: width as u32,
            height: height as u32,
            bgra,
        })
        .ok_or_else(|| "capture: PrintWindow failed".to_string())
    }
}
