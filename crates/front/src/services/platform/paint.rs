use windows_sys::Win32::Foundation::{HWND, RECT};
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::UI::HiDpi::GetDpiForWindow;
use windows_sys::Win32::UI::WindowsAndMessaging::GetClientRect;

use super::canvas;
use crate::model::VideoFrame;
use crate::services::icon::Image;
use crate::services::panel_layout::{MARGIN, layout, shorten};

const CENTRED: DRAW_TEXT_FORMAT = DT_CENTER | DT_TOP | DT_WORDBREAK | DT_NOPREFIX;

/// What the window paints: the help, or the panel.
pub struct Content<'a> {
    pub image: &'a Image,
    pub help: bool,
    /// The details, then the run's state. An empty line is left out.
    pub lines: [&'a str; 2],
}

/// Paints the whole window, and returns the picture. There is none when the window has no area,
/// or when there is no memory for it, and then the window is painted directly.
pub fn window(hwnd: HWND, content: &Content<'_>) -> Option<VideoFrame> {
    // SAFETY: painting occurs only between BeginPaint and EndPaint for this live window; the
    // picture and its BITMAPINFO remain valid for the duration of the copy.
    unsafe {
        let mut painting: PAINTSTRUCT = std::mem::zeroed();
        let dc = BeginPaint(hwnd, &mut painting);
        let mut client: RECT = std::mem::zeroed();
        GetClientRect(hwnd, &mut client);
        let dpi = GetDpiForWindow(hwnd);
        let picture = picture(client.right, client.bottom, dpi, content);
        match &picture {
            Some(picture) => {
                let (width, height) = (client.right, client.bottom);
                let info = canvas::info(width, height);
                let (from, rows) = (picture.bgra.as_ptr().cast(), picture.height);
                let colors = DIB_RGB_COLORS;
                SetDIBitsToDevice(
                    dc,
                    0,
                    0,
                    picture.width,
                    rows,
                    0,
                    0,
                    0,
                    rows,
                    from,
                    &info,
                    colors,
                );
            }
            None => paint(dc, client, dpi, content),
        }
        EndPaint(hwnd, &painting);
        picture
    }
}

/// The content as a picture of this size.
pub fn picture(width: i32, height: i32, dpi: u32, content: &Content<'_>) -> Option<VideoFrame> {
    let client = RECT {
        left: 0,
        top: 0,
        right: width,
        bottom: height,
    };
    canvas::draw(width, height, |dc| paint(dc, client, dpi, content))
}

/// The icon and under it the text, centred together, on white.
fn paint(dc: HDC, client: RECT, dpi: u32, content: &Content<'_>) {
    if content.help {
        super::help::paint(dc, client);
        return;
    }
    let lines = content.lines.iter().copied();
    let text: Vec<&str> = lines.filter(|line| !line.is_empty()).collect();
    let (text, width) = (text.join("\n\n"), client.right - 2 * MARGIN);
    let image = content.image;
    let tall = image.height as i32;
    let placed = layout(client.bottom, tall, dpi, |font| {
        text_height(dc, font, width, &text)
    });
    let room = client.bottom - placed.text_top;
    let text = shorten(&text, |text| {
        text_height(dc, placed.font, width, text) <= room
    });
    // SAFETY: dc is the caller's; the icon's pixels and BITMAPINFO outlive the copy, and the
    // stock brush needs no release.
    unsafe {
        FillRect(dc, &client, GetStockObject(WHITE_BRUSH));
        if placed.icon > 0 && tall > 0 {
            let wide = (i64::from(image.width) * i64::from(placed.icon) / i64::from(tall)) as i32;
            SetStretchBltMode(dc, HALFTONE);
            StretchDIBits(
                dc,
                (client.right - wide) / 2,
                placed.icon_top,
                wide,
                placed.icon,
                0,
                0,
                image.width as i32,
                tall,
                image.bgra.as_ptr().cast(),
                &super::icon::bitmap_info(image),
                DIB_RGB_COLORS,
                SRCCOPY,
            );
        }
    }
    let mut area = RECT {
        left: MARGIN,
        top: placed.text_top,
        right: client.right - MARGIN,
        bottom: client.bottom,
    };
    draw_text(dc, placed.font, &mut area, &text, CENTRED);
}

/// How high the text is at this font size, wrapped in lines of `width`.
fn text_height(dc: HDC, font: i32, width: i32, text: &str) -> i32 {
    let mut area = RECT {
        left: 0,
        top: 0,
        right: width.max(1),
        bottom: 0,
    };
    draw_text(dc, font, &mut area, text, CENTRED | DT_CALCRECT);
    area.bottom
}

fn draw_text(dc: HDC, size: i32, area: &mut RECT, text: &str, format: DRAW_TEXT_FORMAT) {
    if text.is_empty() {
        return;
    }
    let face: Vec<u16> = "Segoe UI\0".encode_utf16().collect();
    let wide: Vec<u16> = text.encode_utf16().collect();
    let (set, precision) = (DEFAULT_CHARSET as u32, OUT_DEFAULT_PRECIS as u32);
    let (clip, quality) = (CLIP_DEFAULT_PRECIS as u32, CLEARTYPE_QUALITY as u32);
    let (pitch, name) = (DEFAULT_PITCH as u32, face.as_ptr());
    // SAFETY: dc is the caller's; the text's length is passed with it and the format does not
    // change it; the font is selected, used and deleted, and the old one restored.
    unsafe {
        SetBkMode(dc, TRANSPARENT as i32);
        SetTextColor(dc, 0x002d2d2d);
        let font = CreateFontW(
            -size, 0, 0, 0, 400, 0, 0, 0, set, precision, clip, quality, pitch, name,
        );
        let old = SelectObject(dc, font);
        DrawTextW(
            dc,
            wide.as_ptr().cast_mut(),
            wide.len() as i32,
            area,
            format,
        );
        SelectObject(dc, old);
        DeleteObject(font);
    }
}
