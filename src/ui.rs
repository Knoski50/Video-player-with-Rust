use crate::{
    app::{App, Sleep, file_name},
    brand::Brand,
    files::Picker,
    glass::{self, Glyph, MOTION, MUTED, SILVER},
    hotkeys::{self, Action},
    preferences::Repeat,
};
use eframe::egui::{
    self, Align, Align2, Color32, Frame, Id, Key, Layout, Margin, Painter, Pos2, Rect, Sense, Ui,
    UiBuilder, pos2, vec2,
};
use std::time::{Duration, Instant};

const INACTIVITY: Duration = Duration::from_millis(2500);
const RATIOS: [(&str, &str); 5] = [
    ("Original", "-1"),
    ("16:9", "16:9"),
    ("4:3", "4:3"),
    ("1:1", "1:1"),
    ("2.35:1", "2.35:1"),
];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Menu {
    Quick,
    Sleep,
    Visual,
    Stereo,
    Devices,
    Open,
    Recent,
    Audio,
    Subtitles,
    Speed,
    Context,
    Aspect,
}

#[derive(Clone, Copy)]
struct Popup {
    menu: Menu,
    anchor: Rect,
    above: bool,
    visible: bool,
    bounds: Rect,
}

#[derive(Clone, Copy, Default)]
struct Hud {
    popup: Option<Popup>,
    child: Option<Popup>,
    hover: Option<(Menu, Instant)>,
    over_row: bool,
}

impl Hud {
    fn show(&mut self, menu: Menu, anchor: Rect, above: bool) {
        let visible = !self
            .popup
            .is_some_and(|popup| popup.visible && popup.menu == menu);
        self.child = None;
        self.hover = None;
        self.popup = Some(Popup {
            menu,
            anchor,
            above,
            visible,
            bounds: Rect::NOTHING,
        });
    }
}

fn hud_id() -> Id {
    Id::new("playback overlay")
}

pub(crate) fn dismiss_menu(ctx: &egui::Context) -> bool {
    ctx.data_mut(|data| {
        let mut hud: Hud = data.get_temp(hud_id()).unwrap_or_default();
        let Some(popup) = hud.popup.as_mut().filter(|popup| popup.visible) else {
            return false;
        };
        popup.visible = false;
        data.insert_temp(hud_id(), hud);
        true
    })
}

pub(crate) fn style(context: &egui::Context) {
    context.set_theme(egui::Theme::Dark);
    let mut visuals = egui::Visuals::dark();
    visuals.override_text_color = Some(SILVER);
    visuals.faint_bg_color = Color32::from_rgb(34, 39, 49);
    visuals.window_fill = Color32::from_rgb(28, 32, 40);
    context.set_visuals(visuals);
}

pub(crate) fn draw(app: &mut App, context: &egui::Context, brand: &Brand) {
    let mut hud: Hud = context.data(|data| data.get_temp(hud_id()).unwrap_or_default());
    let elapsed = app.last_activity.elapsed();
    if let Some(pop) = hud.popup.as_mut()
        && pop.visible
        && matches!(pop.menu, Menu::Quick | Menu::Visual | Menu::Stereo)
    {
        if elapsed >= INACTIVITY && !context.input(|i| i.pointer.any_down()) {
            pop.visible = false;
        } else if elapsed < INACTIVITY {
            context.request_repaint_after(INACTIVITY - elapsed);
        }
    }
    hud.over_row = false;
    let picking = hud
        .child
        .or(hud.popup)
        .is_some_and(|p| p.visible && p.menu == Menu::Subtitles)
        && app.ready();
    app.extensions.picker.update(
        context,
        if picking {
            app.current.as_deref()
        } else {
            None
        },
        app.tracks
            .iter()
            .filter(|t| t.kind == "audio" && !t.external)
            .count(),
    );
    let popup_open = hud.popup.is_some_and(|popup| popup.visible);
    if context.current_pass_index() == 0
        && !popup_open
        && !app.show_playlist
        && !app.show_settings
        && app.ready()
    {
        app.wheel += context.input(|i| {
            i.events
                .iter()
                .filter_map(|e| {
                    if let egui::Event::MouseWheel {
                        unit,
                        delta,
                        modifiers,
                    } = e
                        && modifiers.is_none()
                        && i.pointer.hover_pos().is_some()
                    {
                        Some(
                            delta.y
                                / if *unit == egui::MouseWheelUnit::Point {
                                    40.
                                } else {
                                    1.
                                },
                        )
                    } else {
                        None
                    }
                })
                .sum::<f32>()
        });
        let steps = app.wheel.trunc();
        app.wheel -= steps;
        if steps != 0. {
            app.settings.volume = (app.settings.volume + 5. * f64::from(steps)).clamp(0., 200.);
            app.set_number("volume", app.settings.volume);
            app.flash_volume();
            app.changed(context);
        }
    }
    let keep_visible = !app.ready()
        || !app.settings.auto_hide
        || app.show_playlist
        || app.show_settings
        || popup_open
        || app.seek_preview.is_some()
        || context.input(|input| input.pointer.any_down());
    let show = keep_visible || elapsed < INACTIVITY;
    if !keep_visible && elapsed < INACTIVITY {
        context.request_repaint_after(INACTIVITY - elapsed);
    }
    let alpha = glass::animate(context, hud_id().with("opacity"), show, 0.20);
    if alpha <= 0.001 && app.fullscreen {
        context.set_cursor_icon(egui::CursorIcon::None);
    }

    egui::CentralPanel::default()
        .frame(Frame::new().fill(Color32::BLACK))
        .show(context, |ui| {
            let view = ui.max_rect();
            let background = ui.allocate_rect(view, Sense::click());
            if app.has_video() || app.visual != 0 {
                ui.painter().add(app.video.callback(view));
            } else {
                empty_state(app, ui, view, brand);
            }
            if background.clicked() {
                app.show_settings = false;
                app.capture = None;
            }
            if background.double_clicked() {
                app.fullscreen(context, !app.fullscreen);
            }
            if app.pip.is_none()
                && background.secondary_clicked()
                && let Some(pointer) = background.interact_pointer_pos()
            {
                hud.show(
                    Menu::Context,
                    Rect::from_min_size(pointer, vec2(1.0, 1.0)),
                    false,
                );
                app.last_activity = Instant::now();
                context.request_repaint();
            }
            if let Some(popup) = hud.popup.as_mut()
                && popup.visible
                && popup.bounds.is_positive()
                && context.input(|input| {
                    input.pointer.any_pressed()
                        && input.pointer.interact_pos().is_some_and(|point| {
                            !popup.bounds.contains(point)
                                && !popup.anchor.contains(point)
                                && !hud.child.is_some_and(|c| c.bounds.contains(point))
                        })
                })
            {
                popup.visible = false;
            }
            if !app.fullscreen {
                crate::window::frame(ui, view, alpha);
            }
            if alpha > 0.001 {
                let mut painter = ui.painter().clone();
                painter.set_opacity(alpha);
                overlays(
                    app,
                    ui,
                    &painter,
                    view.translate(vec2(0.0, 6.0 * (1.0 - alpha))),
                    brand,
                    &mut hud,
                );
            }
            // Each animation frame can supersede an earlier delayed repaint.
            // Re-arm deadlines until expiry, including when video is paused.
            let pending = |until: Instant| {
                let left = until.saturating_duration_since(Instant::now());
                if left.is_zero() {
                    return false;
                }
                context.request_repaint_after(left);
                true
            };
            let active = app.volume_until.is_some_and(pending);
            let flash = glass::animate(context, hud_id().with("volume flash"), active, 0.16);
            let opacity = if app.fullscreen || app.pip.is_some() {
                flash
            } else {
                alpha.max(flash)
            };
            if opacity > 0.001 && (app.ready() || app.loading() || !app.playlist.is_empty()) {
                let mut painter = ui.painter().clone();
                painter.set_opacity(opacity);
                volume_controls(app, ui, &painter, view, flash > 0.001);
            }
            let visible = app.ready()
                && app
                    .shortcut
                    .as_ref()
                    .is_some_and(|(_, until)| pending(*until));
            let feedback = glass::animate(context, hud_id().with("shortcut"), visible, 0.16);
            if feedback > 0.001
                && let Some((label, _)) = &app.shortcut
            {
                let mut painter = ui.painter().clone();
                painter.set_opacity(feedback);
                let badge = Rect::from_center_size(
                    pos2(view.center().x, view.top() + view.height() * 0.26),
                    vec2((label.chars().count() as f32 * 8. + 36.).max(94.), 38.),
                );
                glass::plate(&painter, badge, 19, true, true);
                glass::text(
                    &painter,
                    badge.center(),
                    Align2::CENTER_CENTER,
                    label,
                    15.,
                    SILVER,
                );
            }
            if app.show_playlist {
                playlist(app, ui, view);
            } else {
                app.folder = None;
            }
            let open = glass::animate(
                context,
                hud_id().with("menu"),
                hud.popup.is_some_and(|popup| popup.visible),
                MOTION,
            );
            if let Some(popup) = hud.popup {
                if open > 0.001 || popup.visible {
                    draw_popup(app, ui, view, &mut hud, popup, open);
                    if !hud.over_row {
                        hud.hover = None;
                    }
                    if hud.popup.is_some_and(|p| p.visible) {
                        let opacity = glass::animate(
                            context,
                            hud_id().with("submenu"),
                            hud.child.is_some(),
                            0.12,
                        );
                        if let Some(child) = hud.child {
                            draw_popup(app, ui, view, &mut hud, child, opacity * open);
                        }
                    }
                } else {
                    hud.popup = None;
                }
            }
            if !hud.popup.is_some_and(|p| p.visible) {
                hud.child = None;
                hud.hover = None;
            }
            if !popup_open {
                notices(app, ui, view);
            }
        });

    let openness = glass::animate(context, Id::new("settings open"), app.show_settings, 0.20);
    if app.show_settings || openness > 0.0 {
        settings(app, context, openness);
    }
    context.data_mut(|data| data.insert_temp(hud_id(), hud));
}

fn empty_state(app: &mut App, ui: &mut Ui, view: Rect, brand: &Brand) {
    if !app.ready() && !app.loading() && !app.playlist.is_empty() {
        glass::text(
            ui.painter(),
            view.center() - vec2(0., 72.),
            Align2::CENTER_CENTER,
            "Playlist stopped",
            16.,
            MUTED,
        );
        return;
    }
    if app.ready() || app.loading() {
        glass::text(
            ui.painter(),
            view.center() - vec2(0.0, 70.0),
            Align2::CENTER_CENTER,
            if app.loading() {
                "Loading media…"
            } else {
                "Audio playback"
            },
            15.0,
            MUTED,
        );
    } else {
        brand.home(ui.painter(), view);
        let recent = !app.settings.recent.is_empty();
        let mut lockup = Brand::hero(view);
        if recent {
            lockup = lockup.translate(vec2(0., -12.));
        }
        brand.lockup(ui.painter(), lockup, 1.0);
        let button = Rect::from_center_size(
            pos2(view.center().x, lockup.bottom() + 13.0),
            vec2(139.0, 37.0),
        );
        let response = glass::button(ui, button, Id::new("open empty"), "Open files", true);
        let painted = glass::pressed(&response, button);
        glass::plate(ui.painter(), painted, 18, true, false);
        glass::feedback(ui.painter(), &response, painted, 18, false);
        glass::text(
            ui.painter(),
            painted.center(),
            Align2::CENTER_CENTER,
            "Open files…",
            14.0,
            SILVER,
        );
        if recent {
            let n = app
                .settings
                .recent
                .len()
                .min(if view.width() < 720. { 2 } else { 3 });
            let w = ((view.width() - 64.) / n as f32).min(230.);
            let y = view.bottom() - if view.height() < 480. { 35. } else { 61. };
            let mut next = None;
            for (i, entry) in app.settings.recent.iter().take(n).enumerate() {
                let r = Rect::from_center_size(
                    pos2(view.center().x + (i as f32 - (n - 1) as f32 * 0.5) * w, y),
                    vec2(w - 10., 46.),
                );
                let name = file_name(&entry.path);
                let item = glass::button(ui, r, Id::new(("recent tile", i)), &name, true);
                let tile = glass::pressed(&item, r);
                glass::plate(ui.painter(), tile, 13, false, false);
                glass::feedback(ui.painter(), &item, tile, 13, false);
                glass::glyph(
                    ui.painter(),
                    Glyph::Play,
                    tile.left_center() + vec2(21., 0.),
                    0.62,
                    SILVER,
                );
                glass::fitted(
                    ui.painter(),
                    Rect::from_min_max(tile.min + vec2(40., 4.), tile.max - vec2(9., 22.)),
                    &name,
                    13.,
                    SILVER,
                );
                let time = if entry.position > 0. {
                    format!("Resume  ·  {}", clock(entry.position))
                } else {
                    "Play again".to_owned()
                };
                glass::text(
                    ui.painter(),
                    tile.min + vec2(40., 30.),
                    Align2::LEFT_CENTER,
                    &time,
                    11.,
                    MUTED,
                );
                if item
                    .on_hover_text(entry.path.display().to_string())
                    .clicked()
                {
                    next = Some(entry.path.clone());
                }
            }
            if let Some(path) = next {
                app.open_recent(ui.ctx(), path);
            }
        } else {
            glass::text(
                ui.painter(),
                button.center_bottom() + vec2(0., 12.),
                Align2::CENTER_TOP,
                "or drop media here",
                12.,
                MUTED,
            );
        }
        if response.clicked() {
            app.open(ui.ctx(), Picker::Open);
        }
    }
}

struct IconButton {
    id: &'static str,
    label: &'static str,
    glyph: Glyph,
}

fn icon(p: &Painter, ui: &Ui, rect: Rect, icon: IconButton, selected: bool) -> bool {
    let response = glass::button(ui, rect, Id::new(icon.id), icon.label, true);
    let box_rect = glass::pressed(&response, rect);
    glass::feedback(p, &response, box_rect, 16, selected);
    glass::glyph(
        p,
        icon.glyph,
        box_rect.center(),
        box_rect.width().min(box_rect.height()) / 39.0,
        SILVER,
    );
    response.on_hover_text(icon.label).clicked()
}

fn volume_controls(app: &mut App, ui: &Ui, p: &Painter, view: Rect, transient: bool) {
    let bounds = view.shrink2(vec2((view.width() * 0.032).clamp(18., 31.), 22.));
    let corner = if app.fullscreen {
        bounds.right_top()
    } else if view.width() < 620. {
        bounds.right_top() + vec2(0., 26.)
    } else {
        view.right_top() + vec2(-151., 22.)
    };
    let volume = Rect::from_min_size(corner - vec2(180., 0.), vec2(180., 42.));
    glass::plate(p, volume, 21, false, false);
    let lane = Rect::from_min_size(volume.min + vec2(16.0, 14.0), vec2(115.0, 14.0));
    let fraction = (app.settings.volume / 200.0).clamp(0.0, 1.0) as f32;
    let (response, value) = glass::slider(
        ui,
        lane,
        Id::new("volume slider"),
        "Volume",
        fraction,
        0.025,
    );
    glass::rail(
        p,
        lane,
        {
            let target = value.unwrap_or(fraction);
            let direct = response.dragged() || ui.ctx().style().animation_time == 0.0;
            let display = ui.ctx().animate_value_with_time(
                Id::new("volume display"),
                target,
                if direct { 0.0 } else { 0.12 },
            );
            if direct { target } else { display }
        },
        response.hovered() || response.dragged() || response.has_focus(),
        4.5,
    );
    let response_hover = response.hovered() || response.dragged();
    if let Some(value) = value {
        let volume = f64::from((value * 200.0).round());
        if (app.settings.volume - volume).abs() >= 0.5 {
            app.set_number("volume", volume);
            app.changed(ui.ctx());
        }
    }
    if transient || response_hover {
        let badge = Rect::from_center_size(volume.center_bottom() + vec2(0., 24.), vec2(84., 32.));
        glass::plate(p, badge, 11, true, true);
        glass::text(
            p,
            badge.center(),
            Align2::CENTER_CENTER,
            &format!(
                "{:.0}%",
                value.map_or(app.settings.volume, |v| f64::from(v) * 200.)
            ),
            14.,
            SILVER,
        );
    }
    let mute = Rect::from_center_size(volume.right_center() - vec2(23.0, 0.0), vec2(36.0, 34.0));
    if icon(
        p,
        ui,
        mute,
        IconButton {
            id: "mute",
            label: if app.settings.mute { "Unmute" } else { "Mute" },
            glyph: if app.settings.mute {
                Glyph::Muted
            } else {
                Glyph::Volume
            },
        },
        false,
    ) {
        app.action(ui.ctx(), Action::Mute);
    }
}

fn overlays(app: &mut App, ui: &mut Ui, p: &Painter, view: Rect, brand: &Brand, hud: &mut Hud) {
    if app.pip.is_some() {
        let rect = Rect::from_min_size(view.min + vec2(12., 10.), vec2(87., 30.));
        let restore = glass::button(ui, rect, Id::new("restore player"), "Restore", true);
        glass::plate(p, rect, 14, false, false);
        glass::feedback(p, &restore, rect, 14, false);
        glass::text(
            p,
            rect.center(),
            Align2::CENTER_CENTER,
            "Restore",
            13.,
            SILVER,
        );
        if restore.clicked() {
            app.toggle_pip(ui.ctx());
        }
        transport(app, ui, p, view.center() + vec2(0., 8.));
        let lane = Rect::from_min_max(
            view.left_bottom() + vec2(18., -30.),
            view.right_bottom() - vec2(18., 10.),
        );
        let (seek, value) = glass::slider(
            ui,
            lane,
            Id::new("mini seek"),
            "Seek",
            (app.position / app.duration.max(0.001)) as f32,
            0.01,
        );
        glass::rail(
            p,
            lane,
            (app.position / app.duration.max(0.001)) as f32,
            seek.hovered(),
            3.,
        );
        if let Some(v) = value {
            app.command(&[
                "seek",
                &(v as f64 * app.duration).to_string(),
                "absolute+exact",
            ]);
        }
        return;
    }
    let inset = (view.width() * 0.032).clamp(18.0, 31.0);
    let bounds = view.shrink2(vec2(inset, 22.0));
    if app.ready() && app.has_video() {
        let top = Rect::from_min_size(view.min, vec2(view.width(), 108.0));
        glass::gradient(
            p,
            top,
            0.0,
            &[
                (0.0, glass::shade(0, 124)),
                (0.43, glass::shade(0, 54)),
                (1.0, Color32::TRANSPARENT),
            ],
        );
        let bottom = Rect::from_min_max(view.left_bottom() - vec2(0.0, 150.0), view.right_bottom());
        // Leave the middle of the subtitle region brighter than the sides,
        // where the filename and the control capsule need extra contrast.
        let mut scrim = egui::Mesh::default();
        let columns = [
            (0.0, 194_u8),
            (0.25, 136),
            (0.43, 60),
            (0.57, 60),
            (0.75, 136),
            (1.0, 194),
        ];
        for (index, (x, shade)) in columns.into_iter().enumerate() {
            let x = bottom.left() + x * bottom.width();
            scrim.colored_vertex(pos2(x, bottom.top()), Color32::TRANSPARENT);
            scrim.colored_vertex(
                pos2(x, bottom.top() + bottom.height() * 0.5),
                glass::shade(0, shade / 3),
            );
            scrim.colored_vertex(pos2(x, bottom.bottom()), glass::shade(0, shade));
            if index > 0 {
                let i = (index * 3) as u32;
                for row in 0..2 {
                    scrim.add_triangle(i + row - 3, i + row, i + row - 2);
                    scrim.add_triangle(i + row - 2, i + row, i + row + 1);
                }
            }
        }
        p.add(scrim);
    }

    let brand_box = Rect::from_min_size(bounds.min, vec2(49.0, 42.0));
    let a = glass::button(ui, brand_box, Id::new("alara menu"), "Alara menu", true);
    let tile = glass::pressed(&a, brand_box);
    glass::plate(p, tile, 11, false, false);
    glass::feedback(p, &a, tile, 11, selected(hud, Menu::Quick));
    brand.paint_mark(
        p,
        Rect::from_center_size(tile.center(), tile.size() * vec2(0.62, 0.56)),
    );
    if a.clicked() {
        app.show_settings = false;
        app.capture = None;
        app.show_playlist = false;
        hud.show(Menu::Quick, brand_box, false);
    }
    let top_group = Rect::from_min_size(bounds.min + vec2(59.0, 0.0), vec2(134.0, 42.0));
    glass::plate(p, top_group, 21, false, false);
    let open = Rect::from_min_size(top_group.min + vec2(6.0, 4.0), vec2(39.0, 34.0));
    if icon(
        p,
        ui,
        open,
        IconButton {
            id: "open",
            label: "Open media",
            glyph: Glyph::Folder,
        },
        selected(hud, Menu::Open),
    ) {
        app.show_settings = false;
        app.capture = None;
        hud.show(Menu::Open, open, false);
    }
    if icon(
        p,
        ui,
        open.translate(vec2(42.0, 0.0)),
        IconButton {
            id: "queue",
            label: "Playlist",
            glyph: Glyph::Playlist,
        },
        app.show_playlist,
    ) {
        app.show_settings = false;
        app.capture = None;
        app.show_playlist = !app.show_playlist;
    }
    if icon(
        p,
        ui,
        open.translate(vec2(84.0, 0.0)),
        IconButton {
            id: "settings",
            label: "Settings",
            glyph: Glyph::Settings,
        },
        app.show_settings,
    ) {
        app.show_settings = !app.show_settings;
        app.capture = None;
        app.show_playlist = false;
        hud.popup = None;
    }

    if !app.ready() && !app.loading() && app.playlist.is_empty() {
        let rect = Rect::from_min_size(top_group.right_top() + vec2(10., 3.), vec2(91., 36.));
        let r = glass::button(ui, rect, Id::new("recent library"), "Library", true);
        glass::plate(p, rect, 18, false, false);
        glass::feedback(p, &r, rect, 18, false);
        glass::text(
            p,
            rect.center(),
            Align2::CENTER_CENTER,
            "Library",
            14.,
            SILVER,
        );
        if r.clicked() {
            app.folder = Some(crate::folder::Browser::recent(app));
            app.show_playlist = true;
            app.show_settings = false;
            hud.popup = None;
        }
        return;
    }
    if app.ready() || !app.playlist.is_empty() {
        transport(app, ui, p, view.center() - vec2(0.0, 8.0));
    }
    if app.ready() {
        lower_controls(app, ui, p, bounds, hud);
        if let Some((start, delta)) = app.seek_flash {
            let t = start.elapsed().as_secs_f32() / 0.20;
            if t >= 1.0 || ui.ctx().style().animation_time == 0.0 {
                app.seek_flash = None;
            } else {
                let mut paint = p.clone();
                paint.multiply_opacity(1.0 - t * t);
                let sign = delta.signum() as f32;
                let center = view.center() + vec2(sign * (147.0 + 9.0 * t), -8.0);
                glass::plate(
                    &paint,
                    Rect::from_center_size(center, vec2(76.0, 32.0)),
                    16,
                    false,
                    false,
                );
                glass::text(
                    &paint,
                    center,
                    Align2::CENTER_CENTER,
                    &format!("{delta:+.0} s"),
                    14.0,
                    SILVER,
                );
                ui.ctx().request_repaint();
            }
        }
    } else if app.fullscreen {
        let rect = Rect::from_min_size(bounds.right_bottom() - vec2(44.0, 39.0), vec2(44.0, 39.0));
        glass::plate(p, rect, 19, false, false);
        if icon(
            p,
            ui,
            rect.shrink(3.0),
            IconButton {
                id: "exit empty fullscreen",
                label: "Exit fullscreen",
                glyph: Glyph::ExitFullscreen,
            },
            false,
        ) {
            app.fullscreen(ui.ctx(), false);
        }
    }
}

fn selected(hud: &Hud, menu: Menu) -> bool {
    hud.popup
        .is_some_and(|popup| popup.menu == menu && popup.visible)
}

fn transport(app: &mut App, ui: &Ui, p: &Painter, center: Pos2) {
    let playing = app.ready() && !app.paused;
    for (index, (x, size, glyph, label)) in [
        (-90.0, 51.0, Glyph::Back, "Back 10 seconds"),
        (
            0.0,
            77.0,
            if playing { Glyph::Pause } else { Glyph::Play },
            if playing { "Pause" } else { "Play" },
        ),
        (90.0, 51.0, Glyph::Forward, "Forward 10 seconds"),
    ]
    .into_iter()
    .enumerate()
    {
        let rect = Rect::from_center_size(center + vec2(x, 0.0), vec2(size, size));
        let enabled = index == 1 || app.ready();
        let response = glass::button(ui, rect, Id::new(("transport", index)), label, enabled);
        let painted = glass::pressed(&response, rect);
        let radius = (painted.width() * 0.5).round() as u8;
        glass::plate(p, painted, radius, index == 1, false);
        if enabled {
            glass::feedback(p, &response, painted, radius, false);
        }
        if index == 1 {
            let pause = glass::animate(ui.ctx(), Id::new("playing"), playing, 0.15);
            for (icon, alpha) in [(Glyph::Pause, pause), (Glyph::Play, 1.0 - pause)] {
                if alpha > 0.0 {
                    let mut layer = p.clone();
                    layer.multiply_opacity(alpha);
                    glass::glyph(
                        &layer,
                        icon,
                        painted.center(),
                        painted.width() / 42.0 * (0.88 + 0.12 * alpha),
                        SILVER,
                    );
                }
            }
        } else {
            glass::glyph(
                p,
                glyph,
                painted.center(),
                painted.width() / 43.0,
                if enabled { SILVER } else { MUTED },
            );
        }
        if response.on_hover_text(label).clicked() && enabled {
            match index {
                0 => app.command(&["seek", "-10", "relative+exact"]),
                1 => app.action(ui.ctx(), Action::Play),
                _ => app.command(&["seek", "10", "relative+exact"]),
            }
        }
    }
}

fn auto_cc(app: &mut App, ctx: &egui::Context) {
    use crate::extensions::{MODELS, component, toggle_auto};
    toggle_auto(app, ctx);
    if app.settings.auto_cc
        && (!component("engine").is_file()
            || !component(MODELS[app.settings.caption_model.min(3)]).is_file())
    {
        app.tab = 5;
        app.show_settings = true;
        app.capture = None;
    }
}
fn lower_controls(app: &mut App, ui: &Ui, p: &Painter, bounds: Rect, hud: &mut Hud) {
    let group = Rect::from_min_size(bounds.right_bottom() - vec2(238., 69.), vec2(238., 41.));
    glass::plate(p, group, 20, false, false);
    let auto = Rect::from_min_size(group.min + vec2(5., 4.), vec2(42., 33.));
    let on = app.settings.auto_cc;
    let response = glass::button(ui, auto, Id::new("auto cc"), "Auto CC", true);
    let tile = glass::pressed(&response, auto);
    glass::feedback(p, &response, tile, 16, on);
    let badge = Rect::from_center_size(tile.center(), vec2(25., 18.));
    if on {
        p.add(
            egui::epaint::Shadow {
                offset: [0, 0],
                blur: 10,
                spread: 1,
                color: glass::ACCENT.gamma_multiply(0.55),
            }
            .as_shape(badge, egui::CornerRadius::same(4)),
        );
        p.rect_filled(badge, 4, glass::ACCENT);
    } else {
        p.rect_stroke(badge, 4, (1.4, SILVER), egui::StrokeKind::Inside);
    }
    glass::text(
        p,
        badge.center(),
        Align2::CENTER_CENTER,
        "CC",
        12.,
        if on { Color32::BLACK } else { SILVER },
    );
    if response
        .on_hover_text(if on {
            "Auto CC · On"
        } else {
            "Auto CC · Off"
        })
        .clicked()
    {
        auto_cc(app, ui.ctx());
    }
    let button = auto.translate(vec2(45., 0.));
    for (i, menu, glyph, id, label) in [
        (
            0.0,
            Menu::Subtitles,
            Glyph::Subtitles,
            "subtitles",
            "Subtitles",
        ),
        (1.0, Menu::Audio, Glyph::Audio, "audio", "Audio tracks"),
    ] {
        let rect = button.translate(vec2(i * 45.0, 0.0));
        if icon(
            p,
            ui,
            rect,
            IconButton { id, label, glyph },
            selected(hud, menu),
        ) {
            hud.show(menu, rect, true);
        }
    }
    let rate = button.translate(vec2(90.0, 0.0));
    let speed = glass::button(ui, rate, Id::new("speed"), "Playback speed", true);
    let painted = glass::pressed(&speed, rate);
    glass::feedback(p, &speed, painted, 16, selected(hud, Menu::Speed));
    glass::text(
        p,
        painted.center(),
        Align2::CENTER_CENTER,
        &rate_label(app.settings.speed),
        13.0,
        SILVER,
    );
    if speed.on_hover_text("Playback speed").clicked() {
        hud.show(Menu::Speed, rate, true);
    }
    let full = button.translate(vec2(140.0, 0.0));
    if icon(
        p,
        ui,
        full,
        IconButton {
            id: "fullscreen",
            label: if app.fullscreen {
                "Exit fullscreen"
            } else {
                "Fullscreen"
            },
            glyph: if app.fullscreen {
                Glyph::ExitFullscreen
            } else {
                Glyph::Fullscreen
            },
        },
        false,
    ) {
        app.action(ui.ctx(), Action::Fullscreen);
    }

    let title_box = Rect::from_min_max(
        bounds.left_bottom() - vec2(0.0, 78.0),
        pos2(group.left() - 12.0, bounds.bottom() - 45.0),
    );
    glass::fitted(
        p,
        title_box.translate(vec2(0.0, 1.0)),
        &app.title(),
        22.0,
        glass::shade(0, 175),
    );
    glass::fitted(p, title_box, &app.title(), 22.0, SILVER);
    let mut position = app.seek_preview.unwrap_or(app.position);
    let lane = Rect::from_min_max(
        pos2(bounds.left(), bounds.bottom() - 18.0),
        pos2(bounds.right(), bounds.bottom() - 2.0),
    );
    if app.ready() && app.duration > 0.0 {
        let fraction = (position / app.duration).clamp(0.0, 1.0) as f32;
        let (response, value) = glass::slider(
            ui,
            lane,
            Id::new("seek"),
            "Playback position",
            fraction,
            0.0125,
        );
        if let Some(value) = value {
            position = f64::from(value) * app.duration;
            if response.is_pointer_button_down_on() {
                app.seek_preview = Some(position);
            } else {
                app.seek_preview = None;
                app.command(&["seek", &format!("{position:.3}"), "absolute+exact"]);
            }
        } else if response.drag_stopped() || !ui.input(|input| input.pointer.any_down()) {
            app.seek_preview = None;
        }
        glass::rail(
            p,
            lane,
            (position / app.duration) as f32,
            response.hovered() || response.dragged() || response.has_focus(),
            4.0 + 3.0
                * glass::animate(
                    ui.ctx(),
                    Id::new("rail expand"),
                    response.hovered() || response.dragged(),
                    0.15,
                ),
        );
    } else {
        glass::rail(p, lane, 0.0, false, 4.0);
    }
    glass::text(
        p,
        pos2(bounds.left(), bounds.bottom() - 38.0),
        Align2::LEFT_CENTER,
        &format!("{}  /  {}", clock(position), clock(app.duration)),
        13.0,
        MUTED,
    );
}

fn clock(seconds: f64) -> String {
    let t = seconds.max(0.0) as u64;
    if t >= 3600 {
        format!("{}:{:02}:{:02}", t / 3600, t / 60 % 60, t % 60)
    } else {
        format!("{:02}:{:02}", t / 60, t % 60)
    }
}

fn rate_label(speed: f64) -> String {
    format!(
        "{}×",
        format!("{speed:.2}")
            .trim_end_matches('0')
            .trim_end_matches('.')
    )
}

fn menu_title(menu: Menu) -> &'static str {
    match menu {
        Menu::Quick => "Alara",
        Menu::Sleep => "Sleep mode",
        Menu::Visual => "Sound visualization",
        Menu::Stereo => "Stereo mode",
        Menu::Devices => "Audio device",
        Menu::Open => "Open media",
        Menu::Recent => "Recently played",
        Menu::Audio => "Audio tracks",
        Menu::Subtitles => "Subtitles",
        Menu::Speed => "Playback speed",
        Menu::Context => "Playback",
        Menu::Aspect => "Aspect ratio",
    }
}

fn draw_popup(app: &mut App, ui: &mut Ui, view: Rect, hud: &mut Hud, popup: Popup, opacity: f32) {
    let rows = match popup.menu {
        Menu::Quick => 10,
        Menu::Sleep => 4,
        Menu::Visual => 4,
        Menu::Stereo => 5,
        Menu::Devices => app.devices.len().max(1),
        Menu::Open => 4,
        Menu::Recent => app.settings.recent.len().clamp(1, 12),
        Menu::Audio => app
            .tracks
            .iter()
            .filter(|track| track.kind == "audio")
            .count()
            .max(1),
        Menu::Subtitles => {
            3 + app.extensions.picker.entries.len().max(1)
                + app
                    .tracks
                    .iter()
                    .filter(|track| track.kind == "sub")
                    .count()
        }
        Menu::Speed => 7,
        Menu::Context => 14,
        Menu::Aspect => RATIOS.len(),
    };
    let gallery = view.shrink(12.0);
    let child = hud.child.is_some_and(|c| c.menu == popup.menu);
    let parent = hud.popup.unwrap().bounds;
    let width = (if matches!(popup.menu, Menu::Subtitles | Menu::Devices) {
        360.0_f32
    } else {
        240.0
    })
    .min(gallery.width());
    let width = if child {
        let space = (gallery.right() - parent.right()).max(parent.left() - gallery.left());
        width.min((space - 3.).max(140.))
    } else {
        width
    };
    let quick = popup.menu == Menu::Quick;
    let cap = if quick {
        (gallery.bottom() - popup.anchor.bottom() - 10.).max(60.)
    } else {
        gallery.height()
    };
    let height = (46.0 + rows as f32 * 32.0).min(cap);
    let x = if child {
        if gallery.right() - parent.right() >= width + 3.
            || gallery.right() - parent.right() >= parent.left() - gallery.left()
        {
            parent.right() + 3.
        } else {
            parent.left() - width - 3.
        }
    } else if popup.menu == Menu::Context {
        let reserve = 240_f32.min(gallery.width() - width - 3.);
        let x = popup.anchor.left();
        if x - gallery.left() < reserve + 3. && gallery.right() - x - width < reserve + 3. {
            if x + width / 2. < gallery.center().x {
                gallery.right() - width - reserve - 3.
            } else {
                gallery.left() + reserve + 3.
            }
        } else {
            x
        }
    } else if popup.above {
        popup.anchor.right() - width
    } else {
        popup.anchor.left()
    };
    let y = if child {
        popup.anchor.top() - 38.
    } else if popup.above {
        popup.anchor.top() - height - 10.0
    } else {
        popup.anchor.bottom() + 10.0
    };
    let origin = pos2(
        x.clamp(gallery.left(), gallery.right() - width),
        y.clamp(gallery.top(), gallery.bottom() - height),
    );
    let delta = if popup.above {
        7.0
    } else if quick {
        -22.0
    } else {
        -7.0
    };
    let rect = Rect::from_min_size(
        origin + vec2(0.0, delta * (1.0 - opacity)),
        vec2(width, height),
    );
    if let Some(active) = if child {
        hud.child.as_mut()
    } else {
        hud.popup.as_mut()
    } {
        active.bounds = rect;
    }
    let blocker = ui.interact(
        rect,
        Id::new(("glass popup background", child)),
        Sense::click(),
    );
    if popup.visible {
        blocker.widget_info(|| {
            egui::WidgetInfo::labeled(egui::WidgetType::Panel, true, menu_title(popup.menu))
        });
    }
    let mut p = ui.painter().clone();
    p.set_opacity(opacity);
    glass::plate(&p, rect, 16, false, true);
    glass::text(
        &p,
        rect.min + vec2(15.0, 22.0),
        Align2::LEFT_CENTER,
        menu_title(popup.menu),
        14.0,
        SILVER,
    );
    let inner = Rect::from_min_max(rect.min + vec2(8.0, 38.0), rect.max - vec2(8.0, 7.0));
    ui.scope_builder(
        UiBuilder::new()
            .id_salt(("glass popup", popup.menu as u8))
            .max_rect(inner)
            .layout(Layout::top_down(Align::Min)),
        |ui| {
            ui.set_clip_rect(inner);
            if !popup.visible {
                ui.disable();
            }
            ui.set_opacity(opacity);
            ui.spacing_mut().item_spacing.y = 1.0;
            egui::ScrollArea::vertical()
                .max_height(inner.height())
                .auto_shrink([false, true])
                .show(ui, |ui| popup_content(app, ui, hud, popup));
        },
    );
}

fn menu_row(ui: &mut Ui, label: &str, selected: bool, enabled: bool) -> egui::Response {
    let (id, rect) = ui.allocate_space(vec2(ui.available_width(), 31.0));
    let response = glass::button(ui, rect, id, label, enabled);
    let p = ui.painter();
    if enabled {
        glass::feedback(p, &response, rect, 8, selected);
    }
    let color = if enabled {
        SILVER
    } else {
        glass::shade(155, 200)
    };
    glass::fitted(
        p,
        rect.shrink2(vec2(if selected { 26.0 } else { 10.0 }, 0.0)),
        label,
        13.5,
        color,
    );
    if selected {
        let c = rect.left_center() + vec2(13.0, 0.0);
        p.add(egui::Shape::line(
            vec![
                c + vec2(-3.5, 0.5),
                c + vec2(-0.6, 3.2),
                c + vec2(4.3, -3.3),
            ],
            egui::Stroke::new(1.5_f32, SILVER),
        ));
    }
    response
}

fn close_popup(hud: &mut Hud, app: &mut App) {
    if let Some(popup) = hud.popup.as_mut() {
        popup.visible = false;
    }
    app.last_activity = Instant::now();
}

fn popup_content(app: &mut App, ui: &mut Ui, hud: &mut Hud, popup: Popup) {
    let context = ui.ctx().clone();
    match popup.menu {
        Menu::Quick => {
            let ready = app.ready();
            if menu_row(ui, "Picture in picture", false, app.has_video()).clicked() {
                app.toggle_pip(&context);
                close_popup(hud, app);
            }
            if menu_row(
                ui,
                &format!("Loop    ·    {}", app.settings.repeat.label()),
                app.settings.repeat != Repeat::Off,
                true,
            )
            .clicked()
            {
                app.settings.repeat = match app.settings.repeat {
                    Repeat::Off => Repeat::One,
                    Repeat::One => Repeat::All,
                    Repeat::All => Repeat::Off,
                };
                app.changed(&context);
            }
            let recording = app.recording.is_some();
            if menu_row(
                ui,
                if recording {
                    "Stop and save recording"
                } else {
                    "Record clip"
                },
                recording,
                ready
                    && !app.extensions.updating
                    && app.conversion.is_none()
                    && app.current.as_ref().is_some_and(|p| p.is_absolute()),
            )
            .clicked()
            {
                if recording {
                    app.finish_record(&context);
                } else {
                    app.recording = Some(app.position);
                }
                close_popup(hud, app);
            }
            let [a, b] = app.points;
            if menu_row(
                ui,
                if a.is_none() {
                    "A–B loop    ·    Set A"
                } else if b.is_none() {
                    "A–B loop    ·    Set B"
                } else {
                    "A–B loop    ·    Clear"
                },
                a.is_some(),
                ready && (b.is_some() || a.is_none_or(|t| app.position > t)),
            )
            .clicked()
            {
                if b.is_some() {
                    app.points = [None; 2];
                    for k in ["ab-loop-a", "ab-loop-b"] {
                        app.command(&["set", k, "no"]);
                    }
                } else {
                    let i = usize::from(a.is_some());
                    app.points[i] = Some(app.position);
                    app.set_number(["ab-loop-a", "ab-loop-b"][i], app.position);
                }
            }
            if menu_row(
                ui,
                if cfg!(windows) {
                    "Set frame as wallpaper"
                } else {
                    "Save wallpaper frame"
                },
                false,
                app.has_video(),
            )
            .clicked()
            {
                app.set_wallpaper();
                close_popup(hud, app);
            }
            let label = format!("Sleep mode   ·   {}   ›", app.sleep.label());
            let row = menu_row(ui, &label, app.sleep != Sleep::Off, true);
            if row.clicked() {
                hud.child = if hud.child.is_some_and(|c| c.menu == Menu::Sleep) {
                    None
                } else {
                    Some(Popup {
                        menu: Menu::Sleep,
                        anchor: row.rect,
                        above: false,
                        visible: true,
                        bounds: Rect::NOTHING,
                    })
                };
                context.request_repaint();
            }
            let enabled = ready && app.tracks.iter().any(|t| t.kind == "audio");
            submenu(ui, hud, app, Menu::Visual, enabled);
            submenu(ui, hud, app, Menu::Stereo, true);
            if menu_row(
                ui,
                if ready || app.loading() {
                    "End playlist"
                } else {
                    "Restart playlist"
                },
                false,
                !app.playlist.is_empty(),
            )
            .clicked()
            {
                app.action(&context, Action::EndQueue);
                close_popup(hud, app);
            }
            if menu_row(ui, "Sound settings", false, true).clicked() {
                app.tab = 1;
                app.show_settings = true;
                close_popup(hud, app);
            }
        }
        Menu::Sleep => {
            if sleep_picker(app, ui) {
                close_popup(hud, app);
            }
        }
        Menu::Visual => {
            for (index, label) in ["Off", "Spectrum bars", "Waveform", "Spectrogram"]
                .iter()
                .enumerate()
            {
                if menu_row(ui, label, app.visual == index, true).clicked() {
                    app.visualize(index);
                    close_popup(hud, app);
                }
            }
        }
        Menu::Stereo => {
            for (index, label) in [
                "Original",
                "Mono",
                "Left only",
                "Right only",
                "Swap channels",
            ]
            .iter()
            .enumerate()
            {
                if menu_row(
                    ui,
                    label,
                    app.settings.audio.channels == index
                        && !app.settings.audio.karaoke
                        && !app.settings.audio.bypass,
                    true,
                )
                .clicked()
                {
                    let a = &mut app.settings.audio;
                    a.channels = index;
                    a.karaoke = false;
                    a.bypass = false;
                    app.effects_due = Some(Instant::now());
                    app.changed(&context);
                    close_popup(hud, app);
                }
            }
        }
        Menu::Open => {
            for (label, picker) in [
                ("Open files…", Picker::Open),
                ("Open folder…", Picker::Folder),
                ("Add to playlist…", Picker::Add),
            ] {
                if menu_row(ui, label, false, true).clicked() {
                    app.open(&context, picker);
                    close_popup(hud, app);
                }
            }
            submenu(ui, hud, app, Menu::Recent, true);
        }
        Menu::Recent => {
            let mut chosen = None;
            if app.settings.recent.is_empty() {
                menu_row(ui, "No recent files", false, false);
            }
            for entry in app.settings.recent.iter().take(12) {
                if menu_row(ui, &file_name(&entry.path), false, true)
                    .on_hover_text(entry.path.display().to_string())
                    .clicked()
                {
                    chosen = Some(entry.path.clone());
                }
            }
            if let Some(path) = chosen {
                app.open_recent(&context, path);
                close_popup(hud, app);
            }
        }
        Menu::Audio | Menu::Subtitles => {
            let subtitles = popup.menu == Menu::Subtitles;
            let mut chosen = None;
            if subtitles && menu_row(ui, "Hide subtitles", !app.settings.subtitles, true).clicked()
            {
                app.set_bool("sub-visibility", false);
                app.changed(&context);
                close_popup(hud, app);
            }
            let kind = if subtitles { "sub" } else { "audio" };
            let mut tracks = app
                .tracks
                .iter()
                .filter(|track| track.kind == kind)
                .peekable();
            if !subtitles && tracks.peek().is_none() {
                menu_row(ui, "No audio tracks", false, false);
            }
            for track in tracks {
                let selected = track.selected && (!subtitles || app.settings.subtitles);
                let label = if subtitles && track.external && !track.filename.is_empty() {
                    app.extensions
                        .picker
                        .entries
                        .iter()
                        .find(|(_, p)| p == std::path::Path::new(&track.filename))
                        .map(|(label, _)| label.clone())
                        .unwrap_or_else(|| file_name(std::path::Path::new(&track.filename)))
                } else {
                    track.label()
                };
                if menu_row(ui, &label, selected, true).clicked() {
                    chosen = Some(track.id);
                }
            }
            if subtitles && menu_row(ui, "Auto CC", app.settings.auto_cc, true).clicked() {
                auto_cc(app, &context);
                close_popup(hud, app);
            }
            if subtitles && app.ready() {
                let picker = &app.extensions.picker;
                let mut picked = None;
                let mut count = 0;
                for (label, path) in &picker.entries {
                    if app
                        .tracks
                        .iter()
                        .any(|t| t.kind == "sub" && std::path::Path::new(&t.filename) == path)
                    {
                        continue;
                    }
                    count += 1;
                    if menu_row(ui, label, false, true)
                        .on_hover_text(path.display().to_string())
                        .clicked()
                    {
                        picked = Some(path.clone());
                    }
                }
                if count == 0 {
                    menu_row(
                        ui,
                        if picker.loading() {
                            "Finding subtitles…"
                        } else {
                            "No additional matching subtitles"
                        },
                        false,
                        false,
                    );
                }
                if let Some(path) = picked {
                    app.command(&["sub-add", &path.to_string_lossy(), "select"]);
                    app.set_bool("sub-visibility", true);
                    close_popup(hud, app);
                }
                if menu_row(ui, "Browse elsewhere…", false, true).clicked() {
                    app.open(&context, Picker::Subtitle);
                    close_popup(hud, app);
                }
            }
            if let Some(id) = chosen {
                if !subtitles && app.visual != 0 {
                    app.visualize(0);
                }
                app.command(&[
                    "set",
                    if subtitles { "sid" } else { "aid" },
                    &id.to_string(),
                ]);
                if subtitles {
                    app.set_bool("sub-visibility", true);
                }
                close_popup(hud, app);
            }
        }
        Menu::Speed => {
            let mut speed = app.settings.speed;
            if range_row(
                ui,
                "Fine adjustment",
                &format!("{speed:.2}×"),
                &mut speed,
                0.25,
                4.0,
                0.05,
            ) {
                app.set_number("speed", speed);
                app.changed(&context);
            }
            for (value, label) in [
                (0.5, "0.5×"),
                (0.75, "0.75×"),
                (1.0, "Normal · 1×"),
                (1.25, "1.25×"),
                (1.5, "1.5×"),
                (2.0, "2×"),
            ] {
                if menu_row(ui, label, (app.settings.speed - value).abs() < 0.01, true).clicked() {
                    app.set_number("speed", value);
                    app.changed(&context);
                    close_popup(hud, app);
                }
            }
        }
        Menu::Devices => {
            let mut pick = None;
            if app.devices.is_empty() {
                menu_row(ui, "No devices found", false, false);
            }
            for d in &app.devices {
                if menu_row(ui, &d.title, d.kind == app.device, true)
                    .on_hover_text(&d.title)
                    .clicked()
                {
                    pick = Some(d.kind.clone());
                }
            }
            if let Some(id) = pick {
                app.command(&["set", "audio-device", &id]);
                app.device = id;
                close_popup(hud, app);
            }
        }
        Menu::Context => context_menu(app, ui, hud),
        Menu::Aspect => {
            for (label, ratio) in RATIOS {
                if menu_row(ui, label, app.settings.aspect == ratio, true).clicked() {
                    app.settings.aspect = ratio.into();
                    app.apply_aspect();
                    app.changed(&context);
                    close_popup(hud, app);
                }
            }
        }
    }
}

fn submenu(ui: &mut Ui, hud: &mut Hud, app: &App, menu: Menu, enabled: bool) {
    let active = hud.child.is_some_and(|child| child.menu == menu);
    let response = menu_row(ui, &format!("{}   ›", menu_title(menu)), active, enabled);
    if !enabled {
        return;
    }
    let mut open = response.clicked();
    if app.settings.hover_submenus && response.hovered() {
        hud.over_row = true;
        let since = match hud.hover {
            Some((m, t)) if m == menu => t,
            _ => Instant::now(),
        };
        hud.hover = Some((menu, since));
        let delay = Duration::from_millis(130);
        if since.elapsed() >= delay {
            open = true;
        } else {
            ui.ctx()
                .request_repaint_after(delay.saturating_sub(since.elapsed()));
        }
    }
    if active {
        hud.child.as_mut().unwrap().anchor = response.rect;
    } else if open {
        hud.child = Some(Popup {
            menu,
            above: false,
            anchor: response.rect,
            bounds: Rect::NOTHING,
            visible: true,
        });
        ui.ctx().request_repaint();
    }
}
fn context_menu(app: &mut App, ui: &mut Ui, hud: &mut Hud) {
    let ctx = ui.ctx().clone();
    if menu_row(
        ui,
        if app.fullscreen {
            "Exit fullscreen"
        } else {
            "Fullscreen"
        },
        false,
        true,
    )
    .clicked()
    {
        app.action(&ctx, Action::Fullscreen);
        close_popup(hud, app);
    }
    for (label, previous) in [("Previous file", true), ("Next file", false)] {
        if menu_row(ui, label, false, !app.playlist.is_empty()).clicked() {
            app.next(&ctx, previous, false);
            close_popup(hud, app);
        }
    }
    if menu_row(ui, "Stop", false, app.ready() || app.loading()).clicked() {
        app.stop(&ctx);
        close_popup(hud, app);
    }
    for (label, command) in [
        ("Next frame", "frame-step"),
        ("Previous frame", "frame-back-step"),
    ] {
        if menu_row(ui, label, false, app.has_video()).clicked() {
            app.command(&[command]);
            close_popup(hud, app);
        }
    }
    if menu_row(ui, "Capture screenshot", false, app.has_video()).clicked() {
        app.screenshot();
        close_popup(hud, app);
    }
    for menu in [
        Menu::Aspect,
        Menu::Audio,
        Menu::Devices,
        Menu::Stereo,
        Menu::Visual,
        Menu::Subtitles,
    ] {
        submenu(
            ui,
            hud,
            app,
            menu,
            menu != Menu::Visual || (app.ready() && app.tracks.iter().any(|t| t.kind == "audio")),
        );
    }
    if menu_row(ui, "Settings…", false, true).clicked() {
        app.show_settings = true;
        close_popup(hud, app);
    }
}

fn playlist(app: &mut App, ui: &mut Ui, view: Rect) {
    let width = (view.width() * 0.38).clamp(348.0, 445.0);
    let rect = Rect::from_min_max(
        view.right_top() + vec2(-width - 27.0, 82.0),
        view.right_bottom() - vec2(27.0, 104.0),
    );
    ui.interact(rect, Id::new("playlist background"), Sense::click());
    glass::plate(ui.painter(), rect, 20, false, true);
    let area = rect.shrink(13.0);
    ui.scope_builder(
        UiBuilder::new()
            .id_salt("playlist pane")
            .max_rect(area)
            .layout(Layout::top_down(Align::Min)),
        |ui| {
            ui.set_clip_rect(area);
            ui.horizontal(|ui| {
                ui.heading(if app.folder.as_ref().is_some_and(|f| f.library) {
                    "Recent media"
                } else if app.folder.is_some() {
                    "Choose file"
                } else {
                    "Playlist"
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if glass::label_button(ui, "Close", false, true).clicked() {
                        app.show_playlist = false;
                        app.last_activity = Instant::now();
                    }
                });
            });
            if app.folder.is_some() {
                crate::folder::draw(app, ui);
                return;
            }
            ui.horizontal_wrapped(|ui| {
                if glass::label_button(ui, "Choose file", false, true).clicked() {
                    let file = app
                        .current
                        .as_ref()
                        .filter(|p| p.is_absolute())
                        .or_else(|| app.playlist.first())
                        .or_else(|| app.settings.recent.first().map(|r| &r.path));
                    if let Some(dir) = file.and_then(|p| p.parent()).filter(|p| p.is_absolute()) {
                        app.folder = Some(crate::folder::Browser::new(ui.ctx(), dir.to_owned()));
                    } else {
                        app.open(ui.ctx(), Picker::Add);
                    }
                }
                if glass::label_button(ui, "Library", false, true).clicked() {
                    app.folder = Some(crate::folder::Browser::recent(app));
                }
                if glass::label_button(ui, "Shuffle", app.settings.shuffle, true).clicked() {
                    app.toggle_shuffle();
                    app.changed(ui.ctx());
                }
                if glass::label_button(
                    ui,
                    &format!("Repeat · {}", app.settings.repeat.label()),
                    app.settings.repeat != Repeat::Off,
                    true,
                )
                .on_hover_text("Cycle repeat mode")
                .clicked()
                {
                    app.settings.repeat = match app.settings.repeat {
                        Repeat::Off => Repeat::One,
                        Repeat::One => Repeat::All,
                        Repeat::All => Repeat::Off,
                    };
                    app.changed(ui.ctx());
                }
            });
            let mut play = None;
            let mut remove = None;
            egui::ScrollArea::vertical()
                .max_height(ui.available_height())
                .show(ui, |ui| {
                    if app.playlist.is_empty() {
                        ui.weak("No files queued");
                    }
                    for (index, path) in app.playlist.iter().enumerate() {
                        let (id, rect) = ui.allocate_space(vec2(ui.available_width(), 35.0));
                        let remove_box = Rect::from_min_size(
                            rect.right_top() - vec2(32.0, 0.0),
                            vec2(32.0, 35.0),
                        );
                        let play_box = Rect::from_min_max(
                            rect.min,
                            pos2(remove_box.left() - 3.0, rect.bottom()),
                        );
                        let label = file_name(path);
                        let response = glass::button(ui, play_box, id, &label, true);
                        glass::feedback(
                            ui.painter(),
                            &response,
                            play_box,
                            8,
                            app.current.as_ref() == Some(path),
                        );
                        glass::fitted(
                            ui.painter(),
                            play_box.shrink2(vec2(8.0, 0.0)),
                            &label,
                            13.0,
                            SILVER,
                        );
                        if response.on_hover_text(path.display().to_string()).clicked() {
                            play = Some(path.clone());
                        }
                        let erase = glass::button(
                            ui,
                            remove_box,
                            id.with("remove"),
                            "Remove from playlist",
                            true,
                        );
                        glass::feedback(ui.painter(), &erase, remove_box, 8, false);
                        glass::glyph(ui.painter(), Glyph::Close, remove_box.center(), 0.85, MUTED);
                        if erase.on_hover_text("Remove from playlist").clicked() {
                            remove = Some(index);
                        }
                    }
                });
            if let Some(index) = remove {
                app.remove(index);
            }
            if let Some(path) = play {
                app.play(ui.ctx(), path);
            }
        },
    );
}

fn notices(app: &mut App, ui: &mut Ui, view: Rect) {
    if let Some(start) = app.recording {
        let badge = Rect::from_center_size(view.center_top() + vec2(0., 84.), vec2(114., 30.));
        glass::plate(ui.painter(), badge, 10, false, true);
        glass::text(
            ui.painter(),
            badge.center(),
            Align2::CENTER_CENTER,
            &format!("REC   {}", clock((app.position - start).max(0.))),
            13.,
            SILVER,
        );
    }
    let error = app.message.is_some();
    let label = app.message.as_deref().or_else(|| {
        app.notification
            .as_ref()
            .filter(|(_, until)| *until > Instant::now())
            .map(|(msg, _)| msg.as_str())
    });
    if let Some(label) = label {
        let rect = Rect::from_center_size(
            pos2(view.center().x, view.top() + 94.0),
            vec2((view.width() - 60.0).min(560.0), 42.0),
        );
        glass::plate(ui.painter(), rect, 19, false, true);
        let text_box = rect.shrink2(vec2(14.0, 6.0));
        let text_box = if error {
            text_box.with_max_x(text_box.right() - 35.0)
        } else {
            text_box
        };
        glass::fitted(ui.painter(), text_box, label, 13.0, SILVER);
        if error {
            let close =
                Rect::from_center_size(rect.right_center() - vec2(21.0, 0.0), vec2(32.0, 34.0));
            if icon(
                ui.painter(),
                ui,
                close,
                IconButton {
                    id: "dismiss notice",
                    label: "Dismiss",
                    glyph: Glyph::Close,
                },
                false,
            ) {
                app.message = None;
            }
        }
    }
}

fn range_row(
    ui: &mut Ui,
    label: &str,
    display: &str,
    value: &mut f64,
    low: f64,
    high: f64,
    step: f64,
) -> bool {
    let (id, rect) = ui.allocate_space(vec2(ui.available_width(), 32.0));
    let lane = Rect::from_min_size(
        pos2(rect.left() + rect.width() * 0.42, rect.center().y - 6.0),
        vec2((rect.width() * 0.58 - 55.0).max(24.0), 12.0),
    );
    let normalized = ((*value - low) / (high - low)) as f32;
    let (_, fraction) = glass::slider(
        ui,
        lane,
        id,
        label,
        normalized,
        (step / (high - low)) as f32,
    );
    glass::text(
        ui.painter(),
        rect.left_center() + vec2(8.0, 0.0),
        Align2::LEFT_CENTER,
        label,
        13.0,
        SILVER,
    );
    glass::text(
        ui.painter(),
        rect.right_center() - vec2(8.0, 0.0),
        Align2::RIGHT_CENTER,
        display,
        12.0,
        MUTED,
    );
    glass::rail(
        ui.painter(),
        lane,
        fraction.unwrap_or(normalized),
        true,
        4.0,
    );
    let changed = fraction.map(|f| ((low + f64::from(f) * (high - low)) / step).round() * step);
    if let Some(changed) = changed.filter(|value_new| (value_new - *value).abs() > step * 0.25) {
        *value = changed.clamp(low, high);
        true
    } else {
        false
    }
}

fn toggle(ui: &mut Ui, label: &str, value: &mut bool) -> bool {
    let (id, rect) = ui.allocate_space(vec2(ui.available_width(), 32.0));
    let response = glass::button(ui, rect, id, label, true);
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::Checkbox, true, *value, label)
    });
    glass::feedback(ui.painter(), &response, rect, 8, false);
    let switch = Rect::from_center_size(rect.right_center() - vec2(26.0, 0.0), vec2(35.0, 19.0));
    glass::text(
        ui.painter(),
        rect.left_center() + vec2(8.0, 0.0),
        Align2::LEFT_CENTER,
        label,
        13.0,
        SILVER,
    );
    let slide = glass::animate(ui.ctx(), id.with("switch"), *value, 0.15);
    ui.painter().rect_filled(
        switch,
        10,
        glass::ACCENT.gamma_multiply(0.22 + slide * 0.78),
    );
    ui.painter().circle_filled(
        switch.left_center() + vec2(10.0 + 15.0 * slide, 0.0),
        6.5,
        if *value {
            Color32::from_rgb(20, 30, 40)
        } else {
            SILVER
        },
    );
    if response.clicked() {
        *value = !*value;
        true
    } else {
        false
    }
}

fn settings(app: &mut App, context: &egui::Context, openness: f32) {
    if context.input(|input| input.key_pressed(Key::Escape)) && app.capture.is_none() {
        app.show_settings = false;
        return;
    }
    let view = context.content_rect();
    let frame = Frame::new()
        .fill(Color32::from_rgba_unmultiplied(24, 24, 24, 247))
        .corner_radius(14)
        .stroke(egui::Stroke::new(1.0_f32, glass::shade(255, 95)))
        .inner_margin(Margin::same(17))
        .shadow(egui::epaint::Shadow {
            offset: [0, 10],
            blur: 24,
            spread: 0,
            color: glass::shade(0, 160),
        });
    let x = (view.width() * 0.032).clamp(18., 31.) + 149.;
    let slide = 22. * (1. - openness);
    egui::Window::new("Settings")
        .fade_in(false)
        .fade_out(false)
        .interactable(app.show_settings)
        .title_bar(false)
        .collapsible(false)
        .resizable(false)
        .anchor(
            Align2::LEFT_TOP,
            vec2(x.min((view.width() - 505.).max(10.)), 74. - slide),
        )
        .frame(frame.multiply_with_opacity(openness))
        .show(context, |ui| {
            ui.set_opacity(openness);
            ui.set_width((view.width() - 70.0).min(455.0));
            ui.horizontal(|ui| {
                ui.heading("Settings");
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if glass::label_button(ui, "Close", false, true).clicked() {
                        app.show_settings = false;
                        app.capture = None;
                    }
                });
            });
            ui.horizontal_wrapped(|ui| {
                for (i, name) in [
                    "Playback",
                    "Sound",
                    "Video",
                    "Tools",
                    "Shortcuts",
                    "Extensions",
                    #[cfg(windows)]
                    "Windows",
                ]
                .into_iter()
                .enumerate()
                {
                    if glass::label_button(ui, name, app.tab == i, true).clicked() {
                        app.tab = i;
                        app.capture = None;
                    }
                }
            });
            ui.add_space(6.0);
            egui::ScrollArea::vertical()
                .id_salt(("settings", app.tab))
                .max_height((view.height() - 205.0).min(445.0))
                .show(ui, |ui| match app.tab {
                    1 => sound(app, ui),
                    2 => picture(app, ui),
                    3 => tools_panel(app, ui),
                    4 => shortcuts(app, ui),
                    5 => extensions(app, ui),
                    #[cfg(windows)]
                    6 => windows_settings(app, ui),
                    _ => playback_settings(app, ui),
                });
        });
}

fn playback_settings(app: &mut App, ui: &mut Ui) {
    let mut changed = false;
    if toggle(
        ui,
        "Use hardware decoding when available",
        &mut app.settings.hwdec,
    ) {
        app.apply_hwdec();
        changed = true;
    }
    if app.has_video() {
        if app.decoder.is_empty() || app.decoder == "no" {
            ui.weak("Software decoding");
        } else {
            ui.weak(format!("Hardware decoder: {}", app.decoder));
        }
    }
    changed |= toggle(
        ui,
        "Resume from previous position",
        &mut app.settings.resume,
    );
    if toggle(
        ui,
        "Pause on the last video frame",
        &mut app.settings.hold_last_frame,
    ) {
        app.apply_end_mode();
        changed = true;
    }
    if app.settings.hold_last_frame {
        ui.weak("Play replays the video. Seek back to resume there or use Next to continue. Automatic advance and repeat are paused.");
    }
    changed |= toggle(
        ui,
        "Auto-hide playback controls",
        &mut app.settings.auto_hide,
    );
    changed |= toggle(
        ui,
        "Show logo while starting",
        &mut app.settings.startup_animation,
    );
    changed |= toggle(
        ui,
        "Open submenus on hover",
        &mut app.settings.hover_submenus,
    );
    changed |= toggle(ui, "Reduce motion", &mut app.settings.reduce_motion);
    let current = RATIOS
        .iter()
        .position(|item| item.1 == app.settings.aspect)
        .unwrap_or(0);
    if glass::label_button(
        ui,
        &format!("Aspect ratio · {}", RATIOS[current].0),
        false,
        true,
    )
    .on_hover_text("Cycle aspect ratio")
    .clicked()
    {
        app.settings.aspect = RATIOS[(current + 1) % RATIOS.len()].1.into();
        app.apply_aspect();
        changed = true;
    }

    let volume = app.settings.volume;
    if range_row(
        ui,
        "Volume",
        &format!("{volume:.0}%"),
        &mut app.settings.volume,
        0.0,
        200.0,
        1.0,
    ) {
        app.set_number("volume", app.settings.volume);
        changed = true;
    }
    let delay = app.settings.audio_delay;
    if range_row(
        ui,
        "Audio delay",
        &format!("{delay:.2} s"),
        &mut app.settings.audio_delay,
        -10.0,
        10.0,
        0.05,
    ) {
        app.set_number("audio-delay", app.settings.audio_delay);
        changed = true;
    }
    ui.heading("Subtitles");
    let scale = app.settings.subtitle_scale;
    if range_row(
        ui,
        "Size",
        &format!("{scale:.2}×"),
        &mut app.settings.subtitle_scale,
        0.5,
        3.0,
        0.05,
    ) {
        app.set_number("sub-scale", app.settings.subtitle_scale);
        changed = true;
    }
    let position = app.settings.subtitle_position;
    if range_row(
        ui,
        "Position",
        &format!("{position:.0}%"),
        &mut app.settings.subtitle_position,
        0.0,
        150.0,
        1.0,
    ) {
        app.set_number("sub-pos", app.settings.subtitle_position);
        changed = true;
    }
    let delay = app.settings.subtitle_delay;
    if range_row(
        ui,
        "Subtitle delay",
        &format!("{delay:.2} s"),
        &mut app.settings.subtitle_delay,
        -10.0,
        10.0,
        0.05,
    ) {
        app.set_number("sub-delay", app.settings.subtitle_delay);
        changed = true;
    }
    let mut style = toggle(ui, "Bold captions", &mut app.settings.subtitle_bold);
    style |= toggle(ui, "Caption background", &mut app.settings.subtitle_box);
    ui.horizontal_wrapped(|ui| {
        for (i, label) in ["White", "Gold", "Ice", "Mint"].into_iter().enumerate() {
            if glass::label_button(ui, label, i == app.settings.subtitle_color, true).clicked() {
                app.settings.subtitle_color = i;
                style = true;
            }
        }
    });
    let rate = app.settings.subtitle_rate;
    style |= range_row(
        ui,
        "Subtitle speed",
        &format!("{rate:.2}×"),
        &mut app.settings.subtitle_rate,
        0.5,
        2.,
        0.01,
    );
    if style {
        app.caption_style();
        changed = true;
    }
    if toggle(
        ui,
        "Preserve pitch at different speeds",
        &mut app.settings.preserve_pitch,
    ) {
        app.set_bool("audio-pitch-correction", app.settings.preserve_pitch);
        changed = true;
    }
    if changed {
        app.changed(ui.ctx());
    }
}

fn shortcuts(app: &mut App, ui: &mut Ui) {
    if glass::label_button(ui, "Reset all shortcuts", false, true).clicked() {
        app.settings.shortcuts = hotkeys::defaults();
        app.capture = None;
        app.message = None;
        app.changed(ui.ctx());
    }
    for &(action, label, fallback) in hotkeys::SHORTCUTS {
        let binding = app
            .settings
            .shortcuts
            .get(&action)
            .copied()
            .unwrap_or(fallback);
        let capture = app.capture == Some(action);
        ui.horizontal(|ui| {
            ui.label(label);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let label = if capture {
                    "Press keys…".to_owned()
                } else {
                    binding.to_string()
                };
                if glass::label_button(ui, &label, capture, true).clicked() {
                    app.capture = if capture { None } else { Some(action) };
                }
            });
        });
    }
}

fn knob(ui: &mut Ui, label: &str, val: &mut f64, min: f64, max: f64, step: f64, unit: &str) {
    let display = if step < 1. {
        format!("{val:.1}{unit}")
    } else {
        format!("{val:.0}{unit}")
    };
    range_row(ui, label, &display, val, min, max, step);
}
fn choice(ui: &mut Ui, name: &str) -> bool {
    glass::label_button(ui, name, false, true).clicked()
}
fn sound(app: &mut App, ui: &mut Ui) {
    use crate::effects::{BANDS, PRESETS};
    let a = &mut app.settings.audio;
    let before = a.clone();
    ui.horizontal(|ui| {
        if choice(
            ui,
            if a.bypass {
                "Enable effects"
            } else {
                "Bypass effects"
            },
        ) {
            a.bypass = !a.bypass;
        }
        if choice(ui, "Reset sound") {
            *a = Default::default();
        }
    });
    ui.weak(if a.bypass {
        "Bypassed · settings retained"
    } else if a.replay == 0 && a.graph().is_empty() {
        "Original audio · no active filters"
    } else {
        "Processing audio · changes apply automatically"
    });
    ui.horizontal_wrapped(|ui| {
        for (index, label) in ["Equalizer", "Dynamics", "Tone", "Space", "Output"]
            .into_iter()
            .enumerate()
        {
            if glass::label_button(ui, label, index == app.sound_tab, true).clicked() {
                app.sound_tab = index;
            }
        }
    });
    match app.sound_tab {
        0 => {
            toggle(ui, "10-band equalizer", &mut a.eq);
            ui.horizontal_wrapped(|ui| {
                for (label, bands) in PRESETS {
                    let values = bands.map(f64::from);
                    if glass::label_button(ui, label, a.eq && a.bands == values, true).clicked() {
                        a.eq = true;
                        a.bypass = false;
                        a.bands = values;
                        a.gain = -values.into_iter().fold(0.0, f64::max);
                    }
                }
            });
            knob(ui, "Preamp", &mut a.gain, -24., 12., 0.5, " dB");
            for (i, hz) in BANDS.iter().enumerate() {
                knob(
                    ui,
                    &format!("{hz} Hz"),
                    &mut a.bands[i],
                    -20.,
                    20.,
                    0.5,
                    " dB",
                );
            }
            if a.bands != before.bands || a.gain != before.gain {
                a.eq = true;
            }
            toggle(ui, "Two-pass equalizer", &mut a.double);
        }
        1 => {
            ui.heading("Dynamics");
            ui.horizontal(|ui| {
                ui.label("ReplayGain");
                for (i, name) in ["Off", "Track", "Album"].into_iter().enumerate() {
                    if glass::label_button(ui, name, a.replay == i, true).clicked() {
                        a.replay = i;
                    }
                }
            });
            toggle(ui, "Peak limiter during processing", &mut a.limiter);
            toggle(ui, "Dynamic volume normalization", &mut a.normalize);
            toggle(ui, "Compressor", &mut a.compressor);
            if a.compressor {
                toggle(ui, "Peak detection instead of RMS", &mut a.peak);
                knob(ui, "Knee", &mut a.knee, 1., 8., 0.1, "");
                knob(ui, "Threshold", &mut a.threshold, -50., 0., 1., " dB");
                knob(ui, "Ratio", &mut a.ratio, 1., 20., 0.5, "×");
                knob(ui, "Attack", &mut a.attack, 1., 500., 1., " ms");
                knob(ui, "Release", &mut a.release, 5., 2000., 5., " ms");
                knob(ui, "Makeup gain", &mut a.makeup, 0., 24., 0.5, " dB");
            }
        }
        2 => {
            ui.heading("Tone and pitch");
            knob(ui, "Pitch · semitones", &mut a.pitch, -12., 12., 0.5, "");
            knob(ui, "Bass", &mut a.bass, -12., 12., 0.5, " dB");
            knob(
                ui,
                "High pass · 0 off",
                &mut a.highpass,
                0.,
                500.,
                20.,
                " Hz",
            );
            knob(
                ui,
                "Low pass · 0 off",
                &mut a.lowpass,
                0.,
                20000.,
                500.,
                " Hz",
            );
        }
        4 => {
            ui.heading("Audio output");
            ui.weak("Choose a device for this session.");
            let mut pick = None;
            for device in &app.devices {
                let label: String = device.title.chars().take(54).collect();
                if glass::label_button(ui, &label, device.kind == app.device, true)
                    .on_hover_text(&device.title)
                    .clicked()
                {
                    pick = Some(device.kind.clone());
                }
            }
            if let Some(id) = pick {
                app.device = id.clone();
                if let Err(err) = app.player.command(&["set", "audio-device", &id]) {
                    app.message = Some(err);
                }
            }
        }
        _ => {
            ui.heading("Stereo and space");
            ui.weak("Stereo effects mix surround sources down to two channels.");
            ui.horizontal_wrapped(|ui| {
                for (i, label) in ["Original", "Mono", "Left", "Right", "Swap"]
                    .into_iter()
                    .enumerate()
                {
                    if glass::label_button(ui, label, i == a.channels, true).clicked() {
                        a.channels = i;
                        a.karaoke = false;
                    }
                }
            });
            knob(ui, "Balance · L / R", &mut a.balance, -100., 100., 1., "%");
            knob(ui, "Stereo width", &mut a.width, 0., 250., 1., "%");
            toggle(ui, "Headphone spatialization", &mut a.headphones);
            toggle(ui, "Stereo widener", &mut a.widen);
            if a.widen {
                knob(ui, "Delay", &mut a.wide_delay, 1., 100., 1., " ms");
                knob(ui, "Feedback", &mut a.feedback, 0., 90., 1., "%");
                knob(ui, "Crossfeed", &mut a.crossfeed, 0., 80., 1., "%");
                knob(ui, "Dry mix", &mut a.dry, 0., 100., 1., "%");
            }
            toggle(ui, "Stereo rotation", &mut a.spatial);
            if a.spatial {
                knob(ui, "Rotation rate", &mut a.rotate_hz, 0.1, 5., 0.1, " Hz");
            }
            toggle(ui, "Karaoke · cancel center", &mut a.karaoke);
            knob(ui, "Reverb", &mut a.reverb, 0., 100., 1., "%");
            knob(ui, "Room size", &mut a.room, 10., 100., 1., "%");
            knob(ui, "Echo", &mut a.echo, 0., 100., 1., "%");
            toggle(ui, "Chorus", &mut a.chorus);
            toggle(ui, "Phaser", &mut a.phaser);
            toggle(ui, "Tremolo", &mut a.tremolo);
        }
    }
    if before != *a {
        app.effects_due = Some(Instant::now() + Duration::from_millis(100));
        ui.ctx().request_repaint_after(Duration::from_millis(100));
        app.changed(ui.ctx());
    }
}
fn picture(app: &mut App, ui: &mut Ui) {
    let v = &mut app.settings.picture;
    let before = v.clone();
    ui.horizontal(|ui| {
        if choice(ui, "Reset video") {
            *v = Default::default();
        }
        if choice(ui, &format!("Rotation · {}°", (v.rotate % 4) * 90)) {
            v.rotate = (v.rotate % 4 + 1) % 4;
        }
    });
    for (label, value) in [
        ("Brightness", &mut v.brightness),
        ("Contrast", &mut v.contrast),
        ("Saturation", &mut v.saturation),
        ("Hue", &mut v.hue),
        ("Gamma", &mut v.gamma),
    ] {
        knob(ui, label, value, -100., 100., 1., "");
    }
    knob(ui, "Zoom · powers of 2", &mut v.zoom, -1., 2., 0.1, "");
    toggle(ui, "Grayscale", &mut v.gray);
    toggle(ui, "Force deinterlacing", &mut v.deinterlace);
    ui.heading("Video filters");
    ui.weak("CPU filters can increase power use on high-resolution video.");
    knob(ui, "Center crop", &mut v.crop, 0., 40., 1., "%");
    knob(ui, "Sharpen", &mut v.sharpen, 0., 2., 0.1, "");
    toggle(ui, "Noise reduction", &mut v.denoise);
    toggle(ui, "Mirror", &mut v.mirror);
    toggle(ui, "Flip vertically", &mut v.flip);
    toggle(ui, "Invert colors", &mut v.negative);
    toggle(ui, "Sepia", &mut v.sepia);
    if before != *v {
        app.apply_picture();
        app.changed(ui.ctx());
    }
}
fn sleep_picker(app: &mut App, ui: &mut Ui) -> bool {
    let mut pick = None;
    ui.spacing_mut().item_spacing.y = 5.;
    let w = (ui.available_width() - 12.) / 3.;
    for row in [[5, 10, 15], [30, 45, 60], [90, 120, 180]] {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.;
            for mins in row {
                let active = matches!(app.sleep,Sleep::Minutes(m,_) if m==mins);
                if sleep_chip(ui, &format!("{mins} min"), w, active, true) {
                    pick = Some(Sleep::Minutes(
                        mins,
                        Instant::now() + Duration::from_secs(mins * 60),
                    ));
                }
            }
        });
    }
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.;
        if sleep_chip(
            ui,
            "Current media",
            2. * w + 6.,
            app.sleep == Sleep::Current,
            app.ready(),
        ) {
            pick = Some(Sleep::Current);
        }
        if sleep_chip(ui, "Off", w, app.sleep == Sleep::Off, true) {
            pick = Some(Sleep::Off);
        }
    });
    if let Some(mode) = pick {
        app.sleep = mode;
        app.notice(ui.ctx(), format!("Sleep mode · {}", mode.label()));
        true
    } else {
        false
    }
}
fn sleep_chip(ui: &mut Ui, label: &str, width: f32, active: bool, enabled: bool) -> bool {
    let (id, r) = ui.allocate_space(vec2(width, 27.));
    let response = glass::button(ui, r, id, label, enabled);
    let tile = glass::pressed(&response, r);
    let p = ui.painter();
    p.rect_filled(
        tile,
        14,
        if active {
            glass::ACCENT.gamma_multiply(0.22)
        } else {
            glass::shade(255, 17)
        },
    );
    p.rect_stroke(
        tile,
        14,
        (
            1.,
            if active {
                glass::ACCENT
            } else {
                glass::shade(255, 33)
            },
        ),
        egui::StrokeKind::Inside,
    );
    glass::feedback(p, &response, tile, 14, active);
    glass::text(
        p,
        tile.center(),
        Align2::CENTER_CENTER,
        label,
        12.,
        if enabled { SILVER } else { MUTED },
    );
    response.clicked()
}
fn tools_panel(app: &mut App, ui: &mut Ui) {
    ui.heading("Media sources");
    if glass::label_button(ui, "Add external audio…", false, app.ready()).clicked() {
        app.open(ui.ctx(), Picker::Audio);
    }
    ui.weak("Torrent playback · install in Extensions, then run Stream Torrent.cmd.");
    ui.heading(format!("Sleep mode · {}", app.sleep.label()));
    sleep_picker(app, ui);
    if glass::label_button(
        ui,
        "Save playlist · M3U8",
        false,
        app.recording.is_none() && app.conversion.is_none() && !app.playlist.is_empty(),
    )
    .clicked()
    {
        app.save_playlist(ui.ctx());
    }
    if !app.ready() {
        ui.weak(&app.export_status);
        ui.weak("Open media for chapters, loops and bookmarks.");
        return;
    }
    if app.current.as_ref().is_some_and(|p| p.is_absolute()) {
        ui.heading("Convert / export");
        ui.weak("Uses FFmpeg. Set A and B below to export a clip. Otherwise exports the full source without player effects.");
        ui.horizontal_wrapped(|ui| {
            for ext in ["mp4", "mkv", "mp3", "flac", "wav"] {
                if glass::label_button(
                    ui,
                    &ext.to_uppercase(),
                    false,
                    app.recording.is_none() && app.conversion.is_none(),
                )
                .clicked()
                {
                    app.export(ui.ctx(), ext);
                }
            }
        });
        ui.weak(&app.export_status);
    }
    ui.heading("Navigation");
    ui.horizontal_wrapped(|ui| {
        if choice(ui, "Previous chapter") {
            app.command(&["add", "chapter", "-1"]);
        }
        if choice(ui, "Next chapter") {
            app.command(&["add", "chapter", "1"]);
        }
        if choice(ui, "Frame back") {
            app.command(&["frame-back-step"]);
        }
        if choice(ui, "Frame ahead") {
            app.command(&["frame-step"]);
        }
    });
    if app.duration > 0. {
        range_row(
            ui,
            "Jump to",
            &clock(app.jump),
            &mut app.jump,
            0.,
            app.duration,
            1.,
        );
        ui.horizontal(|ui| {
            if choice(ui, "− 1 s") {
                app.jump = (app.jump - 1.).max(0.)
            }
            if choice(ui, "+ 1 s") {
                app.jump = (app.jump + 1.).min(app.duration)
            }
            if choice(ui, "Go") {
                app.command(&["seek", &app.jump.to_string(), "absolute+exact"]);
            }
        });
    }
    ui.heading("A–B loop");
    ui.horizontal_wrapped(|ui| {
        for (i, key) in ["ab-loop-a", "ab-loop-b"].into_iter().enumerate() {
            let label = if i == 0 { "A" } else { "B" };
            if glass::label_button(
                ui,
                &format!("Set {label} · {}", app.points[i].map_or("—".into(), clock)),
                app.points[i].is_some(),
                i == 0 || app.points[0].is_some_and(|a| a < app.position),
            )
            .clicked()
            {
                if i == 0 {
                    app.points[1] = None;
                    app.command(&["set", "ab-loop-b", "no"]);
                }
                app.points[i] = Some(app.position);
                app.set_number(key, app.position);
            }
        }
        if choice(ui, "Clear") {
            app.points = [None; 2];
            for key in ["ab-loop-a", "ab-loop-b"] {
                app.command(&["set", key, "no"]);
            }
        }
    });
    if let Some(path) = app.current.clone().filter(|p| p.is_absolute()) {
        ui.heading("Bookmarks");
        if choice(ui, "Save current position") {
            let marks = app.settings.bookmarks.entry(path.clone()).or_default();
            if !marks.contains(&app.position) {
                marks.push(app.position);
                marks.sort_by(f64::total_cmp);
                app.changed(ui.ctx());
            }
        }
        if let Some(marks) = app.settings.bookmarks.get(&path).cloned() {
            for mark in marks {
                ui.horizontal(|ui| {
                    if choice(ui, &clock(mark)) {
                        app.command(&["seek", &mark.to_string(), "absolute+exact"]);
                    }
                    if choice(ui, "Remove") {
                        app.settings
                            .bookmarks
                            .get_mut(&path)
                            .unwrap()
                            .retain(|x| *x != mark);
                        app.changed(ui.ctx());
                    }
                });
            }
        }
    }
    if !app.chapters.is_empty() {
        ui.heading("Chapters");
        let mut pick = None;
        for (i, ch) in app.chapters.iter().enumerate() {
            let name: String = ch.title.chars().take(36).collect();
            if choice(ui, &format!("{}   {}   {name}", i + 1, clock(ch.time))) {
                pick = Some(i);
            }
        }
        if let Some(i) = pick {
            app.set_number("chapter", i as f64);
        }
    }
    ui.heading("Media information");
    ui.label(app.title());
    for track in &app.tracks {
        let detail = if track.width > 0 {
            format!("{} × {}", track.width, track.height)
        } else if track.rate > 0 {
            format!("{} Hz", track.rate)
        } else {
            String::new()
        };
        ui.weak(format!(
            "{} · {} · {} {detail}",
            track.kind,
            track.label(),
            track.codec
        ));
    }
}

fn extensions(app: &mut App, ui: &mut Ui) {
    use crate::extensions::{self, MODELS, component};
    if !cfg!(windows) && !component("engine").is_file() {
        ui.weak("Optional component downloads are available in the Windows build.");
        return;
    }
    let ctx = ui.ctx().clone();
    let busy = app.extensions.busy();
    ui.weak(if app.extensions.status.is_empty() {
        "Optional downloads · keep Alara open until finished."
    } else {
        &app.extensions.status
    });
    ui.heading(format!("Alara {}", env!("CARGO_PKG_VERSION")));
    if toggle(
        ui,
        "Check GitHub for updates at launch",
        &mut app.settings.update_check,
    ) {
        app.changed(&ctx);
    }
    ui.horizontal(|ui| {
        if glass::label_button(ui, "Check now", false, !busy).clicked() {
            app.extensions.download(&ctx, "update");
        }
    });
    if let Some(tag) = app.extensions.available.clone() {
        ui.label(format!(
            "{tag} available · Save your work before restarting."
        ));
        let idle = app.recording.is_none() && app.conversion.is_none();
        if !idle {
            ui.weak("Finish recording or exporting first.");
        }
        if glass::label_button(ui, "Update and restart", true, !busy && idle).clicked() {
            app.extensions.upgrade(&ctx);
        }
    }
    ui.separator();
    ui.heading("Auto CC");
    let model = MODELS[app.settings.caption_model.min(3)];
    let installed = component("engine").is_file() && component(model).is_file();
    let mut active = app.settings.auto_cc;
    if toggle(ui, "Auto CC for current and future videos", &mut active) {
        extensions::toggle_auto(app, &ctx);
    }
    if toggle(
        ui,
        "Translate speech to English",
        &mut app.settings.translate_cc,
    ) {
        app.changed(&ctx);
        if app.settings.auto_cc {
            extensions::detach(app);
            app.extensions.pending = true;
        }
    }
    if busy {
        ui.weak("Finish processing or turn off Auto CC before clearing subtitles.");
    }
    if app.extensions.confirm_delete {
        ui.label("Delete all Alara-generated SRT and VTT files and turn off Auto CC?");
        ui.horizontal(|ui| {
            if glass::label_button(ui, "Cancel", false, true).clicked() {
                app.extensions.confirm_delete = false;
            }
            if glass::label_button(ui, "Delete all", false, !busy).clicked() {
                app.extensions.confirm_delete = false;
                extensions::delete(app, &ctx);
            }
        });
    } else if glass::label_button(ui, "Delete all generated subtitles", false, !busy).clicked() {
        app.extensions.confirm_delete = true;
    }
    if let Some(srt) = &app.extensions.last {
        if choice(ui, "Show SRT and VTT files") {
            let _ = std::process::Command::new("explorer.exe")
                .arg(srt.parent().unwrap())
                .spawn();
        }
        ui.weak(srt.display().to_string());
    }
    if !installed {
        ui.weak("Choose any model. The Whisper engine installs automatically.");
    }
    if !busy && !component("base").is_file() && choice(ui, "Quick install · Whisper + Base") {
        app.extensions.download(&ctx, "captions");
    }
    for (i, (name, label)) in [
        ("engine", "Whisper.cpp engine"),
        ("tiny", "Tiny · 75 MB"),
        ("base", "Base · 142 MB"),
        ("small", "Small · 466 MB"),
        ("medium", "Medium · 1.5 GB"),
        ("torrent", "BitTorrent · 15 MB"),
    ]
    .into_iter()
    .enumerate()
    {
        if name == "torrent" {
            ui.heading("Torrent support");
            ui.weak("Peers see your IP and receive pieces until you close the stream window.");
        }
        let present = component(name).is_file();
        ui.horizontal(|ui| {
            ui.label(label);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if glass::label_button(ui, if present { "Remove" } else { "Install" }, false, !busy)
                    .clicked()
                {
                    if present {
                        app.extensions.remove(&ctx, name);
                    } else {
                        app.extensions.download(&ctx, name);
                    }
                }
                if present
                    && (1..=4).contains(&i)
                    && glass::label_button(
                        ui,
                        if model == name { "Selected" } else { "Use" },
                        model == name,
                        !busy,
                    )
                    .clicked()
                {
                    app.settings.caption_model = i - 1;
                    if app.settings.auto_cc {
                        extensions::detach(app);
                        app.extensions.pending = true;
                    }
                    app.changed(&ctx);
                }
                if present
                    && name == "torrent"
                    && glass::label_button(ui, "Open…", false, !busy).clicked()
                {
                    let script = extensions::root().with_file_name("torrent_player.py");
                    if let Err(e) = std::process::Command::new(component("torrent"))
                        .arg("-I")
                        .arg(script)
                        .spawn()
                    {
                        app.extensions.status = e.to_string();
                    }
                }
            });
        });
    }
}

#[cfg(windows)]
fn windows_settings(app: &mut App, ui: &mut Ui) {
    ui.heading("Windows media controls");
    let mut changed = toggle(
        ui,
        "Show in Windows media controls",
        &mut app.settings.system_media,
    );
    ui.weak("Enables media keys and supported headset controls. Windows may show playback on the lock screen.");
    if app.settings.system_media {
        changed |= toggle(ui, "Hide media information", &mut app.settings.hide_title);
    }
    changed |= toggle(
        ui,
        "Keep the display awake during video playback",
        &mut app.settings.prevent_sleep,
    );
    changed |= toggle(
        ui,
        "Pause when headphones disconnect",
        &mut app.settings.pause_disconnect,
    );
    ui.weak("Detects a removed selected output or a recognized headset in the device list.");
    if changed {
        app.changed(ui.ctx());
    }
    ui.separator();
    ui.heading("File Explorer");
    ui.weak("Add Play with Alara and Add to Alara playlist to the audio and video context menus for this Windows account.");
    ui.horizontal(|ui| {
        for (label, enable) in [("Add commands", true), ("Remove commands", false)] {
            if glass::label_button(ui, label, false, true).clicked() {
                let note = match crate::desktop::explorer(enable) {
                    Ok(()) if enable => "Explorer commands added".into(),
                    Ok(()) => "Explorer commands removed".into(),
                    Err(e) => format!("Explorer integration failed · {e}"),
                };
                app.notice(ui.ctx(), note);
            }
        }
    });
    ui.weak("On Windows 11, select Show more options to see these commands.");
}
