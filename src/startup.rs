use crate::{app::App, brand::Brand, mpv::Player, preferences::Preferences, ui};
use eframe::{
    egui::{self, Align, Color32, Frame, Layout, UiBuilder},
    glow,
};
use std::{
    path::PathBuf,
    sync::{
        Arc, OnceLock,
        mpsc::{self, Receiver, TryRecvError},
    },
};

pub(crate) struct Launch {
    engine: Receiver<Result<Player, String>>,
    notify: mpsc::Sender<egui::Context>,
    #[cfg(windows)]
    splash: Option<crate::splash::Splash>,
}

impl Launch {
    pub fn begin(_settings: &Preferences) -> Result<Self, String> {
        #[cfg(windows)]
        let splash = crate::splash::Splash::show(_settings);
        let (send, engine) = mpsc::channel();
        let (notify, window) = mpsc::channel::<egui::Context>();
        std::thread::Builder::new()
            .name("alara-playback-init".into())
            .spawn(move || {
                let result = Player::new();
                // Only the worker waits if the renderer isn't ready yet.
                if let Ok(context) = window.recv() {
                    let _ = send.send(result);
                    context.request_repaint();
                }
            })
            .map_err(|error| format!("Cannot start the playback engine: {error}"))?;
        Ok(Self {
            engine,
            notify,
            #[cfg(windows)]
            splash,
        })
    }
}

pub(crate) struct Startup {
    brand: Brand,
    #[cfg(windows)]
    splash: Option<crate::splash::Splash>,
    #[cfg(windows)]
    desktop: crate::desktop::Desktop,
    dissolve: Option<f32>,
    recent: bool,
    system_reduced: bool,
    focused: bool,
    first_paint: Option<Arc<OnceLock<()>>>,
    engine: Receiver<Result<Player, String>>,
    initial_settings: Option<(Preferences, PathBuf, Option<String>)>,
    paths: Vec<PathBuf>,
    app: Option<App>,
    error: Option<String>,
}

impl Startup {
    pub(crate) fn new(
        creation: &eframe::CreationContext<'_>,
        settings: Preferences,
        settings_path: PathBuf,
        issue: Option<String>,
        paths: Vec<PathBuf>,
        launch: Launch,
    ) -> Result<Self, String> {
        let context = creation.egui_ctx.clone();
        ui::style(&context);
        #[cfg(windows)]
        crate::brand::apply_taskbar_icon(creation);

        #[cfg(windows)]
        if launch.splash.is_some() {
            crate::brand::startup_transitions(creation, true);
        }
        let show_logo = settings.startup_animation;
        let brand = Brand::new(&context)?;
        let _ = launch.notify.send(context);
        Ok(Self {
            #[cfg(windows)]
            desktop: crate::desktop::Desktop::new(creation),
            brand,
            #[cfg(windows)]
            splash: launch.splash,
            dissolve: None,
            recent: !settings.recent.is_empty(),
            system_reduced: system_reduced_motion(),
            focused: false,
            first_paint: show_logo.then(|| Arc::new(OnceLock::new())),
            engine: launch.engine,
            initial_settings: Some((settings, settings_path, issue)),
            paths,
            app: None,
            error: None,
        })
    }

    fn initialize(&mut self, context: &egui::Context) {
        let result = match self.engine.try_recv() {
            Ok(result) => result,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => {
                Err("Playback initialization ended unexpectedly".into())
            }
        };
        if let Some((settings, path, issue)) = self.initial_settings.take() {
            match result.and_then(|mut player| {
                player.attach(context);
                App::new(context, player, settings, path, issue)
            }) {
                Ok(app) => self.app = Some(app),
                Err(error) => {
                    eprintln!("Alara: {error}");
                    self.error = Some(error);
                }
            }
        }
    }

    fn status(&self, context: &egui::Context) {
        egui::CentralPanel::default()
            .frame(Frame::new().fill(Color32::BLACK))
            .show(context, |ui| {
                let rect = ui.max_rect();
                let logo = Brand::hero(rect);
                if let Some(done) = &self.first_paint {
                    paint_logo(&self.brand, ui.painter(), rect, self.recent);
                    if done.get().is_none() {
                        // A discarded layout pass must not count as a presented frame.
                        let done = done.clone();
                        let ctx = context.clone();
                        ui.painter().add(egui::PaintCallback {
                            rect,
                            callback: Arc::new(eframe::egui_glow::CallbackFn::new(move |_, _| {
                                if done.set(()).is_ok() {
                                    ctx.request_repaint();
                                }
                            })),
                        });
                    }
                    return;
                }
                if self.error.is_none() {
                    return;
                }
                self.brand.lockup(ui.painter(), logo, 1.0);
                let mut below = rect;
                below.min.y = logo.bottom() - 6.0;
                ui.scope_builder(
                    UiBuilder::new()
                        .max_rect(below)
                        .layout(Layout::top_down(Align::Center)),
                    |ui| {
                        if let Some(error) = &self.error {
                            ui.label("Alara could not start the playback engine.");
                            ui.weak(error);
                            if ui.button("Close").clicked() {
                                context.send_viewport_cmd(egui::ViewportCommand::Close);
                            }
                        }
                    },
                );
            });
    }
}

impl eframe::App for Startup {
    fn update(&mut self, context: &egui::Context, _frame: &mut eframe::Frame) {
        let waiting_for_frame = self
            .first_paint
            .as_ref()
            .is_some_and(|done| done.get().is_none());
        #[cfg(windows)]
        if !waiting_for_frame && self.splash.take().is_some() {
            crate::brand::startup_transitions(_frame, false);
        }
        if !waiting_for_frame && self.initial_settings.is_some() {
            // eframe's single Glow viewport makes the window GL context
            // current before update. Only the client handle comes from the worker.
            self.initialize(context);
        }

        if self.app.is_none() {
            self.paths.extend(context.input(|input| {
                input
                    .raw
                    .dropped_files
                    .iter()
                    .filter_map(|file| file.path.clone())
                    .collect::<Vec<_>>()
            }));
        }
        let focused = context.input(|i| i.focused);
        if focused && !self.focused {
            self.system_reduced = system_reduced_motion();
        }
        self.focused = focused;
        if self.app.is_some() && self.first_paint.is_some() {
            self.dissolve = Some(0.);
        }
        if self.app.is_some() || self.error.is_some() {
            self.first_paint = None;
        }
        if let Some(app) = &mut self.app {
            let reduced = self.system_reduced || app.settings.reduce_motion;
            if reduced != (context.style().animation_time == 0.0) {
                context.style_mut(|s| s.animation_time = if reduced { 0.0 } else { 0.15 });
            }
            app.open_startup_files(context, std::mem::take(&mut self.paths));
            // Let the first UI frame warm textures and fonts under the splash.
            // Count each presented frame once, even on multi-pass layouts.
            let opacity = if !reduced && let Some(elapsed) = self.dissolve {
                let t = (elapsed / 0.20).min(1.);
                if context.current_pass_index() == 0 {
                    let dt = context.input(|i| i.unstable_dt).clamp(0., 1. / 30.);
                    self.dissolve = Some(elapsed + dt);
                }
                t * t * (3. - 2. * t)
            } else {
                1.
            };
            app.launch_opacity = opacity;
            app.update(context, &self.brand);
            #[cfg(windows)]
            self.desktop.sync(app, context);
            if opacity >= 1. {
                self.dissolve = None;
            } else {
                // Home already contains the exact launch scene. Fade its
                // controls only, so the logo stays at full contrast.
                if app.ready() || app.loading() || !app.playlist.is_empty() {
                    let mut paint = context.layer_painter(egui::LayerId::new(
                        egui::Order::Tooltip,
                        egui::Id::new("launch dissolve"),
                    ));
                    paint.set_opacity(1. - opacity);
                    paint_logo(&self.brand, &paint, context.content_rect(), self.recent);
                }
                context.request_repaint();
            }
        } else {
            self.status(context);
        }
    }

    fn on_exit(&mut self, gl: Option<&glow::Context>) {
        if let Some(app) = &mut self.app {
            app.on_exit(gl);
        }
    }

    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0, 0.0, 0.0, 1.0]
    }
}

fn paint_logo(brand: &Brand, paint: &egui::Painter, rect: egui::Rect, recent: bool) {
    brand.home(paint, rect);
    brand.lockup(paint, Brand::home_rect(rect, recent), 1.);
}

fn system_reduced_motion() -> bool {
    #[cfg(windows)]
    {
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            SPI_GETCLIENTAREAANIMATION, SystemParametersInfoW,
        };
        let mut enabled = 1i32;
        // SPI_GETCLIENTAREAANIMATION writes a Win32 BOOL to the supplied pointer.
        let success = unsafe {
            SystemParametersInfoW(
                SPI_GETCLIENTAREAANIMATION,
                0,
                (&mut enabled as *mut i32).cast(),
                0,
            )
        };
        success != 0 && enabled == 0
    }
    #[cfg(not(windows))]
    {
        false
    }
}
