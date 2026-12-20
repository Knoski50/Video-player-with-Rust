//! First paint before winit, OpenGL, egui fonts and libmpv are ready.
use crate::preferences::Preferences;
use std::ptr::{null, null_mut};
use windows_sys::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM},
        Graphics::Gdi::*,
        System::LibraryLoader::GetModuleHandleW,
        UI::{HiDpi::*, WindowsAndMessaging::*},
    },
    w,
};

// Owned and destroyed on the main thread. No extra message loop or timer.
pub struct Splash(HWND);

impl Splash {
    pub fn show(settings: &Preferences) -> Option<Self> {
        if !settings.startup_animation {
            return None;
        }
        // Match winit's DPI mode before creating the process's first HWND.
        unsafe {
            SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
            let scale = GetDpiForSystem() as f32 / 96.;
            let instance = GetModuleHandleW(null());
            let class = WNDCLASSW {
                lpfnWndProc: Some(paint),
                hInstance: instance,
                hbrBackground: GetStockObject(BLACK_BRUSH) as _,
                lpszClassName: w!("AlaraStartup"),
                ..std::mem::zeroed()
            };
            if RegisterClassW(&class) == 0 {
                return None;
            }
            let [width, height] = settings.size.map(|v| (v * scale).round() as i32);
            let [x, y] = settings
                .position
                .map(|p| p.map(|v| (v * scale).round() as i32))
                .unwrap_or([
                    (GetSystemMetrics(SM_CXSCREEN) - width) / 2,
                    (GetSystemMetrics(SM_CYSCREEN) - height) / 2,
                ]);
            let hwnd = CreateWindowExW(
                WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
                class.lpszClassName,
                null(),
                WS_POPUP,
                x,
                y,
                width,
                height,
                null_mut(),
                null_mut(),
                instance,
                null(),
            );
            if hwnd.is_null() {
                return None;
            }
            let splash = Self(hwnd);
            if MonitorFromWindow(hwnd, MONITOR_DEFAULTTONULL).is_null() {
                return None;
            }
            ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            UpdateWindow(hwnd);
            Some(splash)
        }
    }
}
impl Drop for Splash {
    fn drop(&mut self) {
        // Only the owner destroys this popup. WM_CLOSE is ignored below.
        unsafe {
            DestroyWindow(self.0);
        }
    }
}

unsafe extern "system" fn paint(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    // WM_PAINT borrows a DC for this HWND. The icon is a private copy of
    // resource 101, so release it immediately after drawing.
    unsafe {
        match msg {
            WM_CLOSE => 0,
            WM_PAINT => {
                let mut ps: PAINTSTRUCT = std::mem::zeroed();
                let dc = BeginPaint(hwnd, &mut ps);
                let mut rect: RECT = std::mem::zeroed();
                GetClientRect(hwnd, &mut rect);
                let scale = GetDpiForWindow(hwnd) as f32 / 96.;
                let side =
                    ((rect.bottom as f32 * 0.16).clamp(60. * scale, 108. * scale)).round() as i32;
                let icon = LoadImageW(
                    GetModuleHandleW(null()),
                    std::ptr::without_provenance(101),
                    IMAGE_ICON,
                    side,
                    side,
                    LR_DEFAULTCOLOR,
                );
                if !icon.is_null() {
                    DrawIconEx(
                        dc,
                        (rect.right - side) / 2,
                        (rect.bottom - side) / 2,
                        icon,
                        side,
                        side,
                        0,
                        null_mut(),
                        DI_NORMAL,
                    );
                    DestroyIcon(icon);
                }
                EndPaint(hwnd, &ps);
                0
            }
            _ => DefWindowProcW(hwnd, msg, wp, lp),
        }
    }
}
