use eframe::egui::{
    self, Color32, ColorImage, Painter, Rect, TextureHandle, TextureOptions, pos2, vec2,
};

pub(crate) const LOCKUP: &[u8] = include_bytes!("../assets/lockup.png");
pub(crate) const NAME: &str = "Alara";
const UV: Rect = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));

pub(crate) struct Brand {
    lockup: TextureHandle,
    mark: TextureHandle,
    backdrop: std::cell::OnceCell<TextureHandle>,
}

impl Brand {
    pub(crate) fn new(context: &egui::Context) -> Result<Self, String> {
        fn texture(
            context: &egui::Context,
            name: &str,
            png: &[u8],
        ) -> Result<TextureHandle, String> {
            let image = eframe::icon_data::from_png_bytes(png)
                .map_err(|error| format!("Cannot load {name}: {error}"))?;
            let pixels = ColorImage::from_rgba_unmultiplied(
                [image.width as usize, image.height as usize],
                &image.rgba,
            );
            Ok(context.load_texture(
                name,
                pixels,
                TextureOptions::LINEAR.with_mipmap_mode(Some(egui::TextureFilter::Linear)),
            ))
        }

        Ok(Self {
            backdrop: Default::default(),
            lockup: texture(context, "Alara logo", LOCKUP)?,
            mark: texture(context, "Alara mark", include_bytes!("../assets/mark.png"))?,
        })
    }

    pub(crate) fn icon() -> Result<egui::IconData, String> {
        eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png"))
            .map_err(|error| format!("Cannot load the Alara window icon: {error}"))
    }

    pub(crate) fn wallpaper() -> &'static ColorImage {
        static WALL: std::sync::OnceLock<ColorImage> = std::sync::OnceLock::new();
        WALL.get_or_init(|| {
            let mut image = ColorImage::filled([320, 180], Color32::BLACK);
            for y in 0..180 {
                for x in 0..320 {
                    let u = x as f32 / 319.;
                    let v = y as f32 / 179.;
                    let light = (-((u - 0.34).powi(2) * 6. + (v - 0.12).powi(2) * 5.)).exp();
                    let mist = (-((u - 0.76).powi(2) * 7. + (v - 0.40).powi(2) * 6.)).exp();
                    let wave = 0.87 + 0.035 * (u * 6.).sin();
                    let edge = (-(v - wave).abs() * 25.).exp() * 5.
                        + (-(v - 0.93 + 0.02 * (u * 7.).sin()).abs() * 65.).exp() * 8.;
                    image[(x, y)] = Color32::from_rgb(
                        (4. + light * 12. + mist * 7. + edge) as u8,
                        (6. + light * 22. + mist * 10. + edge * 1.3) as u8,
                        (10. + light * 32. + mist * 22. + edge * 1.8) as u8,
                    );
                }
            }
            image
        })
    }

    pub(crate) fn home_rect(view: Rect, recent: bool) -> Rect {
        Self::hero(view).translate(vec2(0., if recent { -12. } else { 0. }))
    }

    pub(crate) fn home(&self, p: &Painter, view: Rect) {
        let tex = self.backdrop.get_or_init(|| {
            let image = Self::wallpaper().clone();
            p.ctx()
                .load_texture("Midnight", image, TextureOptions::LINEAR)
        });
        p.image(tex.id(), view, UV, Color32::WHITE);
    }
    pub(crate) fn hero(view: Rect) -> Rect {
        let width = (view.width() * 0.54)
            .min((view.height() - 180.0).max(110.0) / 0.80)
            .min(300.0);
        Rect::from_center_size(view.center() - vec2(0.0, 29.0), vec2(width, width * 0.80))
    }

    pub(crate) fn lockup(&self, painter: &Painter, rect: Rect, opacity: f32) {
        painter.image(self.lockup.id(), rect, UV, white(opacity));
    }

    pub(crate) fn paint_mark(&self, painter: &Painter, rect: Rect) {
        painter.image(self.mark.id(), rect, UV, Color32::WHITE);
    }
}

fn white(opacity: f32) -> Color32 {
    Color32::from_white_alpha((opacity.clamp(0.0, 1.0) * 255.0).round() as u8)
}

#[cfg(windows)]
pub(crate) fn apply_taskbar_icon(window: &impl raw_window_handle::HasWindowHandle) {
    use raw_window_handle::RawWindowHandle;
    use windows_sys::Win32::{
        System::LibraryLoader::GetModuleHandleW,
        UI::WindowsAndMessaging::{ICON_BIG, LoadIconW, SendMessageW, WM_SETICON},
    };

    let Ok(handle) = window.window_handle() else {
        return;
    };
    let RawWindowHandle::Win32(win32) = handle.as_raw() else {
        return;
    };
    window_style(win32.hwnd.get() as _);
    unsafe {
        // Resource 101 is shared with the executable shell icon and remains
        // valid for the life of the module. egui applies the small window icon.
        let module = GetModuleHandleW(std::ptr::null());
        if !module.is_null() {
            let icon = LoadIconW(module, std::ptr::without_provenance(101));
            if !icon.is_null() {
                SendMessageW(
                    win32.hwnd.get() as _,
                    WM_SETICON,
                    ICON_BIG as usize,
                    icon as isize,
                );
            }
        }
    }
}

#[cfg(windows)]
pub(crate) fn window_style(hwnd: windows_sys::Win32::Foundation::HWND) -> bool {
    // Windows 11 corner preference and the player's dark silver border.
    unsafe {
        let rounded = DwmSetWindowAttribute(hwnd, 33, &2, 4) >= 0;
        DwmSetWindowAttribute(hwnd, 34, &0x00453830, 4);
        rounded
    }
}

#[cfg(windows)]
pub(crate) fn startup_transitions(
    window: &impl raw_window_handle::HasWindowHandle,
    disabled: bool,
) {
    if let Ok(handle) = window.window_handle()
        && let raw_window_handle::RawWindowHandle::Win32(win) = handle.as_raw()
    {
        // DWMWA_TRANSITIONS_FORCEDISABLED applies only to this HWND.
        unsafe {
            DwmSetWindowAttribute(win.hwnd.get() as _, 3, &u32::from(disabled), 4);
        }
    }
}

#[cfg(windows)]
#[link(name = "dwmapi")]
unsafe extern "system" {
    pub(crate) fn DwmSetWindowAttribute(
        hwnd: *mut std::ffi::c_void,
        attr: u32,
        value: *const u32,
        size: u32,
    ) -> i32;
}
