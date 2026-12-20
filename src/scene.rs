use crate::brand::{self, Brand};
use eframe::egui::{Pos2, Rect, vec2};

// A single cached, top-down DIB avoids both background erases and separate
// logo blits during the handoff. Limit temporary memory on large displays.
pub(crate) struct Scene {
    pub width: i32,
    pub height: i32,
    pub pixels: Vec<[u8; 4]>,
}
impl Scene {
    pub fn new(w: i32, h: i32, scale: f32, recent: bool) -> Option<Self> {
        let factor = (1600. / w.max(h) as f32).min(1.);
        let width = (w as f32 * factor).round() as usize;
        let height = (h as f32 * factor).round() as usize;
        let mut pixels = Vec::with_capacity(width * height);
        let wall = Brand::wallpaper();
        let columns: Vec<_> = (0..width)
            .map(|x| (2 * x + 1) * wall.width() / (2 * width))
            .collect();
        for y in 0..height {
            let row = (2 * y + 1) * wall.height() / (2 * height);
            pixels.extend(columns.iter().map(|&x| {
                let c = wall[(x, row)];
                [c.b(), c.g(), c.r(), 255]
            }));
        }
        let view = Rect::from_min_size(Pos2::ZERO, vec2(w as f32, h as f32) / scale);
        let logo = Brand::home_rect(view, recent);
        let px = |n: f32| (n * scale * factor).round() as u32;
        let icon = eframe::icon_data::from_png_bytes(brand::LOCKUP).ok()?;
        let src = image::RgbaImage::from_raw(icon.width, icon.height, icon.rgba)?;
        let logo_pixels = image::imageops::resize(
            &src,
            px(logo.width()),
            px(logo.height()),
            image::imageops::FilterType::Triangle,
        );
        let left = px(logo.left());
        let top = px(logo.top());
        for (x, y, pixel) in logo_pixels.enumerate_pixels() {
            let x = (left + x) as usize;
            let y = (top + y) as usize;
            if x >= width || y >= height {
                continue;
            }
            let [r, g, b, a] = pixel.0;
            let dst = &mut pixels[y * width + x];
            for (channel, fg) in dst.iter_mut().zip([b, g, r]) {
                *channel =
                    ((fg as u16 * a as u16 + *channel as u16 * (255 - a as u16) + 127) / 255) as u8;
            }
        }
        Some(Self {
            width: width as i32,
            height: height as i32,
            pixels,
        })
    }
}

#[test]
fn splash_matches_home_at_common_dpi_scales() {
    for (w, h, scale, recent) in [
        (560, 360, 1., false),
        (1400, 788, 1.25, true),
        (3840, 2160, 2., false),
    ] {
        let scene = Scene::new(w, h, scale, recent).unwrap();
        assert!(scene.width <= 1600 && scene.height <= 1600);
        assert_eq!(scene.pixels.len(), (scene.width * scene.height) as usize);
        let wall = Brand::wallpaper()[(0, 0)];
        assert_eq!(scene.pixels[0], [wall.b(), wall.g(), wall.r(), 255]);
        let view = Rect::from_min_size(Pos2::ZERO, vec2(w as f32, h as f32) / scale);
        let expected = Brand::home_rect(view, recent).expand(2.);
        let mut highlights = 0;
        for (i, pixel) in scene.pixels.iter().enumerate() {
            if pixel[2] > 150 {
                let x = i % scene.width as usize;
                let y = i / scene.width as usize;
                assert!(expected.contains(Pos2::new(
                    x as f32 * view.width() / scene.width as f32,
                    y as f32 * view.height() / scene.height as f32
                )));
                highlights += 1;
            }
        }
        assert!(highlights > 100);
    }
}
