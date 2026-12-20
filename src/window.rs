use crate::glass;
use eframe::egui::{
    self, CursorIcon as C, Id, Rect, ResizeDirection as D, Sense, Ui, ViewportCommand as V, vec2,
};

pub fn frame(ui: &Ui, view: Rect, alpha: f32) {
    let ctx = ui.ctx();
    let max = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
    let mut p = ui.painter().clone();
    if !max {
        p.rect_stroke(
            view,
            7,
            (1., glass::shade(195, 42)),
            egui::StrokeKind::Inside,
        );
        if let Some(pos) = ctx.pointer_hover_pos() {
            let x = if pos.x < view.left() + 6. {
                -1
            } else if pos.x > view.right() - 6. {
                1
            } else {
                0
            };
            let y = if pos.y < view.top() + 6. {
                -1
            } else if pos.y > view.bottom() - 6. {
                1
            } else {
                0
            };
            let edge = match (x, y) {
                (-1, -1) => Some((D::NorthWest, C::ResizeNwSe)),
                (1, 1) => Some((D::SouthEast, C::ResizeNwSe)),
                (-1, 1) => Some((D::SouthWest, C::ResizeNeSw)),
                (1, -1) => Some((D::NorthEast, C::ResizeNeSw)),
                (-1, 0) => Some((D::West, C::ResizeHorizontal)),
                (1, 0) => Some((D::East, C::ResizeHorizontal)),
                (0, -1) => Some((D::North, C::ResizeVertical)),
                (0, 1) => Some((D::South, C::ResizeVertical)),
                _ => None,
            };
            if let Some((edge, cursor)) = edge {
                ctx.set_cursor_icon(cursor);
                if ctx.input(|i| i.pointer.primary_pressed()) {
                    ctx.send_viewport_cmd(V::BeginResize(edge));
                }
            }
        }
    }
    let strip = Rect::from_min_max(view.min + vec2(6., 6.), view.right_top() - vec2(140., -49.));
    let drag = ui.interact(strip, Id::new("window drag"), Sense::click_and_drag());
    if drag.double_clicked() {
        ctx.send_viewport_cmd(V::Maximized(!max));
    } else if drag.drag_started_by(egui::PointerButton::Primary) {
        ctx.send_viewport_cmd(V::StartDrag);
    }
    if alpha <= 0.001 {
        return;
    }
    p.multiply_opacity(alpha);
    for (i, label) in [
        "Minimize",
        if max { "Restore" } else { "Maximize" },
        "Close",
    ]
    .into_iter()
    .enumerate()
    {
        let rect = Rect::from_min_size(
            view.right_top() + vec2(-134. + i as f32 * 41., 9.),
            vec2(38., 30.),
        );
        let response = glass::button(ui, rect, Id::new(("window", i)), label, true);
        let tile = glass::pressed(&response, rect);
        glass::feedback(&p, &response, tile, 7, false);
        let c = tile.center();
        let stroke = (1.2, glass::SILVER);
        match i {
            0 => {
                p.line_segment([c - vec2(5., 0.), c + vec2(5., 0.)], stroke);
            }
            1 => {
                let square = Rect::from_center_size(c, vec2(10., 10.));
                if max {
                    p.add(egui::Shape::line(
                        vec![c + vec2(-2., -5.), c + vec2(5., -5.), c + vec2(5., 2.)],
                        stroke,
                    ));
                }
                p.rect_stroke(
                    if max {
                        square.shrink(1.).translate(vec2(-1., 1.))
                    } else {
                        square
                    },
                    1,
                    stroke,
                    egui::StrokeKind::Inside,
                );
            }
            _ => {
                for d in [vec2(4.6, 4.6), vec2(4.6, -4.6)] {
                    p.line_segment([c - d, c + d], stroke);
                }
            }
        }
        if response.on_hover_text(label).clicked() {
            ctx.send_viewport_cmd(match i {
                0 => V::Minimized(true),
                1 => V::Maximized(!max),
                _ => V::Close,
            });
        }
    }
}
