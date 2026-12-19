use eframe::egui::{
    self, Color32, ColorImage, Painter, Rect, TextureHandle, TextureOptions, pos2, vec2,
};

pub(crate) const NAME: &str = "Alara";
const UV: Rect = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));

pub(crate) struct Brand {
    lockup: TextureHandle,
    mark: TextureHandle,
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
            Ok(context.load_texture(name, pixels, TextureOptions::LINEAR))
        }

        Ok(Self {
            lockup: texture(
                context,
                "Alara logo",
                include_bytes!("../assets/lockup.png"),
            )?,
            mark: texture(context, "Alara mark", include_bytes!("../assets/mark.png"))?,
        })
    }

    pub(crate) fn icon() -> Result<egui::IconData, String> {
        eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png"))
            .map_err(|error| format!("Cannot load the Alara window icon: {error}"))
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
