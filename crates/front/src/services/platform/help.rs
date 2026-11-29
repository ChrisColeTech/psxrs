use windows_sys::Win32::Foundation::RECT;
use windows_sys::Win32::Graphics::Gdi::*;

const TEXT: &str = "psxrs shell controls\n\nF1    Help\nF3    Capture window\nF11 / Alt+Enter    Fullscreen\nEsc    Close\n\nKeyboard\nX / Space Cross    Z Circle    C Square    V Triangle\nQ / E L1 / R1      1 / 3 L2 / R2\nArrows D-pad       Enter Options       Backspace Create\n\nControllers\nDualSense, DualShock 4, and XInput pads are detected automatically.\nInput and control-pipe events are written to run.log.";

pub fn paint(dc: HDC, client: RECT) {
    // SAFETY: dc is valid for the active paint cycle; GDI objects are restored and deleted before return.
    unsafe {
        let brush = CreateSolidBrush(0x00f5f5f5);
        FillRect(dc, &client, brush);
        DeleteObject(brush);
        SetBkMode(dc, TRANSPARENT as i32);
        SetTextColor(dc, 0x002d2d2d);
        let face: Vec<u16> = "Segoe UI\0".encode_utf16().collect();
        let font = CreateFontW(
            -20,
            0,
            0,
            0,
            400,
            0,
            0,
            0,
            DEFAULT_CHARSET as u32,
            OUT_DEFAULT_PRECIS as u32,
            CLIP_DEFAULT_PRECIS as u32,
            CLEARTYPE_QUALITY as u32,
            DEFAULT_PITCH as u32,
            face.as_ptr(),
        );
        let old = SelectObject(dc, font);
        let mut area = RECT {
            left: 36,
            top: 28,
            right: client.right - 36,
            bottom: client.bottom - 28,
        };
        let mut text: Vec<u16> = TEXT.encode_utf16().collect();
        DrawTextW(
            dc,
            text.as_mut_ptr(),
            text.len() as i32,
            &mut area,
            DT_LEFT | DT_TOP | DT_WORDBREAK | DT_NOPREFIX,
        );
        SelectObject(dc, old);
        DeleteObject(font);
    }
}
