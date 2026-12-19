use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontId, Id, Key, Mesh, Painter, Pos2, Rect, Response,
    Sense, Shape, Stroke, StrokeKind, Ui, WidgetInfo, WidgetType, pos2, vec2,
};

pub(crate) const SILVER: Color32 = Color32::from_rgb(248, 250, 255);
pub(crate) const MUTED: Color32 = Color32::from_rgb(193, 204, 219);
pub(crate) const ACCENT: Color32 = Color32::from_rgb(156, 210, 255);
pub(crate) const MOTION: f32 = 0.18;

pub(crate) fn animate(ctx: &egui::Context, id: Id, active: bool, duration: f32) -> f32 {
    let seconds = if ctx.style().animation_time == 0.0 {
        0.0
    } else {
        duration
    };
    ctx.animate_bool_with_time_and_easing(id, active, seconds, egui::emath::easing::cubic_out)
}

pub(crate) fn shade(gray: u8, opacity: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(gray, gray, gray, opacity)
}

/// A small vertex gradient; the geometry follows the rounded silhouette.
pub(crate) fn gradient(p: &Painter, rect: Rect, radius: f32, stops: &[(f32, Color32)]) {
    let mut mesh = Mesh::default();
    let mut rows: Vec<_> = stops.iter().map(|(position, _)| *position).collect();
    if radius > 0.0 {
        for arc in [0.04, 0.13, 0.28, 0.50, 0.75, 1.0] {
            let y = radius * arc / rect.height();
            rows.extend([y, 1.0 - y]);
        }
        rows.sort_unstable_by(f32::total_cmp);
        rows.dedup();
    }
    for (i, t) in rows.into_iter().enumerate() {
        let right = stops.partition_point(|&(position, _)| position < t);
        let (left_t, left_color) = stops[right.saturating_sub(1)];
        let (right_t, right_color) = stops[right];
        let color = if left_t == right_t {
            right_color
        } else {
            let fraction = (t - left_t) / (right_t - left_t);
            let [r, g, b, a] = std::array::from_fn(|index| {
                egui::lerp(
                    f32::from(left_color[index])..=f32::from(right_color[index]),
                    fraction,
                )
                .round() as u8
            });
            Color32::from_rgba_premultiplied(r, g, b, a)
        };
        let y = rect.top() + rect.height() * t;
        let edge = (radius - (y - rect.top()).min(rect.bottom() - y)).max(0.0);
        let inset = radius - (radius * radius - edge * edge).max(0.0).sqrt();
        mesh.colored_vertex(pos2(rect.left() + inset, y), color);
        mesh.colored_vertex(pos2(rect.right() - inset, y), color);
        if i > 0 {
            let n = (i * 2) as u32;
            mesh.add_triangle(n - 2, n - 1, n);
            mesh.add_triangle(n - 1, n + 1, n);
        }
    }
    p.add(mesh);
}

pub(crate) fn plate(p: &Painter, rect: Rect, radius: u8, bright: bool, panel: bool) {
    let rounding = CornerRadius::same(radius);
    let shadow = egui::epaint::Shadow {
        offset: [0, if panel { 9 } else { 5 }],
        blur: if panel { 24 } else { 16 },
        spread: 0,
        color: shade(0, if panel { 127 } else { 100 }),
    };
    p.add(shadow.as_shape(rect, rounding));
    p.rect_filled(
        rect,
        rounding,
        if panel {
            Color32::from_rgba_unmultiplied(30, 34, 43, 245)
        } else {
            Color32::from_rgba_unmultiplied(30, 40, 56, if bright { 176 } else { 160 })
        },
    );
    let inner = rect.shrink(1.0);
    let r = f32::from(radius.saturating_sub(1)).min(inner.height() * 0.5);
    gradient(
        p,
        inner,
        r,
        &[
            (0.0, shade(255, if bright { 46 } else { 28 })),
            (0.42, shade(255, if bright { 25 } else { 10 })),
            (1.0, shade(255, 4)),
        ],
    );
    p.rect_stroke(
        rect,
        rounding,
        Stroke::new(1.0_f32, shade(240, if bright { 90 } else { 51 })),
        StrokeKind::Inside,
    );
    let edge_y = rect.top() + 1.1;
    let dx = (rect.width() - 2.0 * f32::from(radius)).max(rect.width() * 0.26) * 0.37;
    let x = rect.center().x;
    let mut reflection = Mesh::default();
    for (px, opacity) in [
        (x - dx, 0),
        (x - dx * 0.35, 80),
        (x + dx * 0.47, 42),
        (x + dx, 0),
    ] {
        reflection.colored_vertex(pos2(px, edge_y), shade(255, opacity));
        reflection.colored_vertex(pos2(px, edge_y + 2.3), Color32::TRANSPARENT);
    }
    for n in [0, 2, 4] {
        reflection.add_triangle(n, n + 1, n + 2);
        reflection.add_triangle(n + 1, n + 2, n + 3);
    }
    p.add(reflection);
}

pub(crate) fn button(ui: &Ui, rect: Rect, id: Id, label: &str, enabled: bool) -> Response {
    let response = ui.interact(
        rect,
        id,
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, enabled, label));
    if enabled {
        response.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        response
    }
}

pub(crate) fn feedback(p: &Painter, response: &Response, rect: Rect, radius: u8, selected: bool) {
    let hover = animate(
        &response.ctx,
        response.id.with("hover"),
        response.hovered() || response.has_focus(),
        0.15,
    );
    let light = (hover * 39.0) as u8 + if selected { 24 } else { 0 };
    if light > 0 {
        p.rect_filled(rect, radius, shade(255, light));
    }
    if response.has_focus() {
        p.rect_stroke(
            rect,
            radius,
            Stroke::new(1.0_f32, shade(255, 155)),
            StrokeKind::Inside,
        );
    }
}

pub(crate) fn pressed(response: &Response, rect: Rect) -> Rect {
    let push = animate(
        &response.ctx,
        response.id.with("press"),
        response.is_pointer_button_down_on(),
        0.12,
    );
    rect.scale_from_center(1.0 - push * 0.065)
}

pub(crate) fn text(p: &Painter, xy: Pos2, anchor: Align2, text: &str, size: f32, color: Color32) {
    p.text(xy, anchor, text, FontId::proportional(size), color);
}

pub(crate) fn fitted(p: &Painter, rect: Rect, text: &str, size: f32, color: Color32) {
    let mut job = egui::text::LayoutJob::simple_singleline(
        text.to_owned(),
        FontId::proportional(size),
        color,
    );
    job.wrap.max_width = rect.width();
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    let galley = p.layout_job(job);
    p.galley(
        pos2(rect.left(), rect.center().y - galley.size().y * 0.5),
        galley,
        color,
    );
}

pub(crate) fn label_button(ui: &mut Ui, label: &str, selected: bool, enabled: bool) -> Response {
    let width = ui
        .painter()
        .layout_no_wrap(label.to_owned(), FontId::proportional(13.0), SILVER)
        .size()
        .x;
    let (id, rect) = ui.allocate_space(vec2(width + 22.0, 32.0));
    let response = button(ui, rect, id, label, enabled);
    let painted = pressed(&response, rect);
    if enabled {
        ui.painter().rect_filled(painted, 10, shade(255, 9));
        feedback(ui.painter(), &response, painted, 10, selected);
    }
    text(
        ui.painter(),
        painted.center(),
        Align2::CENTER_CENTER,
        label,
        13.0,
        if enabled { SILVER } else { MUTED },
    );
    response
}

pub(crate) fn rail(p: &Painter, rect: Rect, value: f32, active: bool, height: f32) {
    let center = rect.center().y;
    let track = Rect::from_min_max(
        pos2(rect.left(), center - height * 0.5),
        pos2(rect.right(), center + height * 0.5),
    );
    let x = egui::lerp(track.x_range(), value.clamp(0.0, 1.0));
    p.rect_filled(track.translate(vec2(0.0, 1.0)), 4, shade(0, 122));
    p.rect_filled(track, 4, shade(241, 80));
    if x > track.left() {
        p.rect_filled(
            Rect::from_min_max(track.min, pos2(x, track.bottom())),
            4,
            ACCENT,
        );
    }
    if active {
        p.circle_filled(pos2(x, center + 1.0), 6.5, shade(0, 120));
        p.circle_filled(pos2(x, center), 5.0, SILVER);
    }
}

/// Returns a normalized value without owning playback or preferences state.
pub(crate) fn slider(
    ui: &Ui,
    rect: Rect,
    id: Id,
    label: &str,
    value: f32,
    step: f32,
) -> (Response, Option<f32>) {
    let response = ui.interact(rect.expand2(vec2(0.0, 4.0)), id, Sense::click_and_drag());
    response.widget_info(|| WidgetInfo::slider(true, f64::from(value), label));
    let pointer =
        (response.is_pointer_button_down_on() || response.clicked() || response.drag_stopped())
            .then(|| response.interact_pointer_pos())
            .flatten()
            .map(|pos| ((pos.x - rect.left()) / rect.width()).clamp(0.0, 1.0));
    let keyboard = if response.has_focus() {
        ui.input(|input| {
            let direction = i32::from(input.key_pressed(Key::ArrowRight))
                - i32::from(input.key_pressed(Key::ArrowLeft));
            (direction != 0).then_some(value + (direction as f32) * step)
        })
    } else {
        None
    };
    (
        response,
        pointer.or(keyboard).map(|value| value.clamp(0.0, 1.0)),
    )
}

#[derive(Clone, Copy)]
pub(crate) enum Glyph {
    Folder,
    Playlist,
    Settings,
    Volume,
    Muted,
    Play,
    Pause,
    Back,
    Forward,
    Subtitles,
    Audio,
    Fullscreen,
    ExitFullscreen,
    Close,
}

pub(crate) fn glyph(p: &Painter, glyph: Glyph, center: Pos2, scale: f32, color: Color32) {
    let at = |x, y| center + vec2(x * scale, y * scale);
    let stroke = Stroke::new(1.65 * scale, color);
    let line = |a: (f32, f32), b: (f32, f32)| {
        p.line_segment([at(a.0, a.1), at(b.0, b.1)], stroke);
    };
    match glyph {
        Glyph::Play => {
            p.add(Shape::convex_polygon(
                vec![at(-5.0, -8.0), at(8.0, 0.0), at(-5.0, 8.0)],
                color,
                Stroke::NONE,
            ));
        }
        Glyph::Pause => {
            for x in [-3.8, 3.8] {
                p.rect_filled(
                    Rect::from_center_size(at(x, 0.0), vec2(4.5, 15.5) * scale),
                    2,
                    color,
                );
            }
        }
        Glyph::Back | Glyph::Forward => {
            let direction = if matches!(glyph, Glyph::Back) {
                -1.0
            } else {
                1.0
            };
            let points = (0..=19)
                .map(|i| {
                    let t = -1.52 + i as f32 * 0.29;
                    at(direction * 8.6 * t.cos(), 8.6 * t.sin() + 1.1)
                })
                .collect();
            p.add(Shape::line(points, stroke));
            line((0.8 * direction, -11.0), (4.0 * direction, -7.5));
            line((0.8 * direction, -4.1), (4.0 * direction, -7.5));
            text(
                p,
                at(0.0, 2.0),
                Align2::CENTER_CENTER,
                "10",
                8.0 * scale,
                color,
            );
        }
        Glyph::Folder => {
            p.add(Shape::closed_line(
                vec![
                    at(-9.0, 6.0),
                    at(-9.0, -6.0),
                    at(-2.0, -6.0),
                    at(0.0, -3.6),
                    at(9.0, -3.6),
                    at(9.0, 6.0),
                ],
                stroke,
            ));
        }
        Glyph::Playlist => {
            for y in [-5.0, 0.0, 5.0] {
                line((-5.0, y), (8.0, y));
                p.circle_filled(at(-8.5, y), 0.95 * scale, color);
            }
        }
        Glyph::Settings => {
            p.circle_stroke(center, 5.7 * scale, stroke);
            p.circle_stroke(center, 2.1 * scale, stroke);
            for i in 0..8 {
                let t = i as f32 * std::f32::consts::TAU / 8.0;
                line(
                    (t.cos() * 6.0, t.sin() * 6.0),
                    (t.cos() * 8.4, t.sin() * 8.4),
                );
            }
        }
        Glyph::Subtitles => {
            p.rect_stroke(
                Rect::from_min_max(at(-9.0, -6.1), at(9.0, 6.1)),
                3,
                stroke,
                StrokeKind::Middle,
            );
            line((-5.6, -0.1), (1.0, -0.1));
            line((3.4, -0.1), (5.6, -0.1));
            line((-5.6, 2.8), (-2.8, 2.8));
            line((-0.3, 2.8), (5.6, 2.8));
        }
        Glyph::Audio => {
            for (x, h) in [(-8.0, 2.0), (-4.0, 5.5), (0.0, 8.0), (4.0, 5.5), (8.0, 2.7)] {
                line((x, -h), (x, h));
            }
        }
        Glyph::Fullscreen | Glyph::ExitFullscreen => {
            let inward = matches!(glyph, Glyph::ExitFullscreen);
            let (corner, end) = if inward { (4.0, 8.0) } else { (8.0, 3.0) };
            for x in [-1.0, 1.0] {
                for y in [-1.0, 1.0] {
                    line((x * end, y * corner), (x * corner, y * corner));
                    line((x * corner, y * corner), (x * corner, y * end));
                }
            }
        }
        Glyph::Volume | Glyph::Muted => {
            p.add(Shape::convex_polygon(
                vec![
                    at(-9.0, -2.5),
                    at(-6.0, -2.5),
                    at(-1.0, -6.5),
                    at(-1.0, 6.5),
                    at(-6.0, 2.5),
                    at(-9.0, 2.5),
                ],
                color,
                Stroke::NONE,
            ));
            if matches!(glyph, Glyph::Muted) {
                line((2.0, -2.0), (7.5, 3.5));
                line((7.5, -2.0), (2.0, 3.5));
            } else {
                for r in [4.0, 7.6] {
                    let points = (0..=6)
                        .map(|i| {
                            let t = -0.76 + i as f32 * 0.25;
                            at(r * t.cos(), r * t.sin())
                        })
                        .collect();
                    p.add(Shape::line(points, stroke));
                }
            }
        }
        Glyph::Close => {
            line((-4.8, -4.8), (4.8, 4.8));
            line((4.8, -4.8), (-4.8, 4.8));
        }
    }
}
