use std::ptr;

use windows_sys::Win32::Foundation::RECT;
use windows_sys::Win32::Graphics::Gdi::{COLOR_WINDOW, UpdateWindow};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AdjustWindowRectEx, CS_HREDRAW, CS_VREDRAW, CreateWindowExW, DestroyIcon, ICON_BIG, ICON_SMALL,
    IDC_ARROW, KillTimer, LoadCursorW, RegisterClassW, SW_SHOW, SendMessageW, SetTimer, ShowWindow,
    WM_SETICON, WNDCLASSW, WS_CLIPCHILDREN,
};

use super::{icon, message_loop, sizing, test_window};
use crate::constants::window;
use crate::model::FrontHost;
use crate::services::icon::Image;

pub fn run(
    shown: &super::Shown<'_>,
    config: config::Config,
    host: &mut dyn FrontHost,
    session: &mut crate::services::session::Session,
) -> Result<config::Config, String> {
    let class = wide(window::CLASS_NAME);
    let title = wide(shown.title);
    let image: &Image = shown.image;
    let mut state = message_loop::State {
        host,
        session,
        image,
        details: shown.details.to_string(),
        run_state: None,
        config,
        restore: None,
        resizing: false,
        error: None,
        help: false,
        help_window: ptr::null_mut(),
        feedback: String::new(),
        cap_effective: None,
        last_metrics: 0.0,
        title: super::title::Title::new(shown.title),
        shows: Default::default(),
        axes: Default::default(),
        choice: Default::default(),
        close_started: None,
    };
    // SAFETY: class/title are NUL-terminated for the duration of registration and creation; state
    // remains live until the message loop receives WM_DESTROY.
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let instance = GetModuleHandleW(ptr::null());
        let descriptor = WNDCLASSW {
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(message_loop::procedure),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: instance,
            hIcon: ptr::null_mut(),
            hCursor: LoadCursorW(ptr::null_mut(), IDC_ARROW),
            hbrBackground: (COLOR_WINDOW + 1) as _,
            lpszMenuName: ptr::null(),
            lpszClassName: class.as_ptr(),
        };
        if RegisterClassW(&descriptor) == 0 {
            return Err(window::WINDOW_ERROR.to_string());
        }
        let mut rect = RECT {
            left: 0,
            top: 0,
            right: state.config.width as i32,
            bottom: state.config.height as i32,
        };
        let test = state.session.test.is_some();
        let (extended, style) = test_window::styles(test);
        AdjustWindowRectEx(&mut rect, style, 0, extended);
        let hwnd = CreateWindowExW(
            extended,
            class.as_ptr(),
            title.as_ptr(),
            // a run may place its video window inside this one; painting leaves it alone
            style | WS_CLIPCHILDREN,
            i32::MIN,
            i32::MIN,
            rect.right - rect.left,
            rect.bottom - rect.top,
            ptr::null_mut(),
            ptr::null_mut(),
            instance,
            (&mut state as *mut message_loop::State<'_>).cast(),
        );
        if hwnd.is_null() {
            return Err(window::WINDOW_ERROR.to_string());
        }
        let window_icon = icon::create(image)?;
        SendMessageW(hwnd, WM_SETICON, ICON_BIG as usize, window_icon as isize);
        SendMessageW(hwnd, WM_SETICON, ICON_SMALL as usize, window_icon as isize);
        match test {
            true => test_window::show(hwnd),
            false => {
                ShowWindow(hwnd, SW_SHOW);
            }
        }
        UpdateWindow(hwnd);
        if SetTimer(hwnd, 1, 16, None) == 0 {
            windows_sys::Win32::UI::WindowsAndMessaging::DestroyWindow(hwnd);
            DestroyIcon(window_icon);
            return Err(window::WINDOW_ERROR.to_string());
        }
        super::choice::install(hwnd, &mut state);
        state.host.window_ready(hwnd as isize);
        match state.host.set_fps_limit(state.config.fps_limit) {
            Ok(()) => state.cap_effective = Some(state.config.fps_limit),
            Err(error) => state.session.logger.line(&error),
        }
        sizing::initial_fullscreen(hwnd, &mut state);
        let result = message_loop::run(&mut state);
        KillTimer(hwnd, 1);
        DestroyIcon(window_icon);
        result?;
    }
    Ok(state.config)
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}
