//! First paint before winit, OpenGL, egui fonts and libmpv are ready.
use crate::{brand, preferences::Preferences, scene::Scene};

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

                lpszClassName: w!("AlaraStartup"),
                ..std::mem::zeroed()
            };
            if RegisterClassW(&class) == 0 {
                return None;
            }
            let [width, height] = [settings.size[0].max(560.), settings.size[1].max(360.)]
                .map(|v| (v * scale).round() as i32);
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
            // The popup has no standard non-client frame. Give it an explicit
            // rounded region on systems without DWM corner preferences.
            if !brand::window_style(hwnd) {
                let diameter = (16. * scale).round() as i32;
                let region = CreateRoundRectRgn(0, 0, width + 1, height + 1, diameter, diameter);
                if !region.is_null() && SetWindowRgn(hwnd, region, 0) == 0 {
                    DeleteObject(region);
                }
            }
            brand::DwmSetWindowAttribute(hwnd, 3, &1, 4);
            let scene = Scene::new(width, height, scale, !settings.recent.is_empty())?;
            SCENE.with(|slot| slot.replace(Some(scene)));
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
            SCENE.with(|slot| slot.take());
        }
    }
}

thread_local! {
    static SCENE:std::cell::RefCell<Option<Scene>>=const{std::cell::RefCell::new(None)};
}

unsafe extern "system" fn paint(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    // The scene stays borrowed until StretchDIBits has copied the pixels.
    unsafe {
        match msg {
            WM_CLOSE => 0,
            WM_ERASEBKGND => 1,
            WM_PAINT => {
                let mut ps: PAINTSTRUCT = std::mem::zeroed();
                let dc = BeginPaint(hwnd, &mut ps);
                let mut rect: RECT = std::mem::zeroed();
                GetClientRect(hwnd, &mut rect);
                SCENE.with(|slot| {
                    if let Some(scene) = slot.borrow().as_ref() {
                        let mut info: BITMAPINFO = std::mem::zeroed();
                        info.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
                        info.bmiHeader.biWidth = scene.width;
                        info.bmiHeader.biHeight = -scene.height;
                        info.bmiHeader.biPlanes = 1;
                        info.bmiHeader.biBitCount = 32;
                        StretchDIBits(
                            dc,
                            0,
                            0,
                            rect.right,
                            rect.bottom,
                            0,
                            0,
                            scene.width,
                            scene.height,
                            scene.pixels.as_ptr().cast(),
                            &info,
                            DIB_RGB_COLORS,
                            SRCCOPY,
                        );
                    }
                });
                EndPaint(hwnd, &ps);
                0
            }
            _ => DefWindowProcW(hwnd, msg, wp, lp),
        }
    }
}
