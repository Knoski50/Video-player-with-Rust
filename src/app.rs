use crate::{
    brand::{Brand, NAME},
    files::{self, FilesResult, Picker},
    hotkeys::{self, Action, Binding},
    mpv::{self, Player, Property, Track},
    preferences::{Preferences, Repeat},
    video::Video,
};
use eframe::{
    egui::{self, ViewportCommand},
    glow,
};
use std::{
    collections::HashSet,
    path::{Path, PathBuf},
    sync::mpsc::{Receiver, TryRecvError},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

#[derive(PartialEq)]
enum Phase {
    Idle,
    Loading { command: u64, started: bool },
    Ready,
    Stopping { command: u64 },
}

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Sleep {
    Off,
    Minutes(u64, Instant),
    Current,
}
impl Sleep {
    pub fn label(self) -> String {
        match self {
            Self::Off => "Off".into(),
            Self::Current => "Current media".into(),
            Self::Minutes(_, due) => format!(
                "{} min",
                due.saturating_duration_since(Instant::now())
                    .as_secs()
                    .div_ceil(60)
                    .max(1)
            ),
        }
    }
}
pub(crate) struct App {
    pub extensions: crate::extensions::Extensions,
    pub folder: Option<crate::folder::Browser>,
    pub wheel: f32,
    pub player: Player,
    pub video: Video,
    pub settings: Preferences,
    settings_path: PathBuf,
    pub playlist: Vec<PathBuf>,
    pub current: Option<PathBuf>,
    pending: Option<PathBuf>,
    phase: Phase,
    pub position: f64,
    pub duration: f64,
    pub paused: bool,
    pub launch_opacity: f32,
    at_end: bool,
    pub tracks: Vec<Track>,
    pub recording: Option<f64>,
    pub visual: usize,
    visual_track: i64,
    visual_video: Option<i64>,
    pub shortcut: Option<(String, Instant)>,
    pub volume_until: Option<Instant>,
    wallpaper: Option<u64>,
    pub decoder: String,
    pub devices: Vec<Track>,
    pub chapters: Vec<Track>,
    pub device: String,
    pub conversion: Option<Receiver<String>>,
    pub export_status: String,
    pub pip: Option<(egui::Vec2, Option<egui::Pos2>, bool)>,
    pub fullscreen: bool,
    pub show_playlist: bool,
    pub show_settings: bool,
    pub tab: usize,
    pub sound_tab: usize,
    pub torrent: Option<String>,
    pub effects_due: Option<Instant>,
    pub sleep: Sleep,
    pub jump: f64,
    pub points: [Option<f64>; 2],
    pub capture: Option<Action>,
    pub seek_flash: Option<(Instant, f64)>,
    pub seek_preview: Option<f64>,
    pub last_activity: Instant,
    pub message: Option<String>,
    pub notification: Option<(String, Instant)>,
    request: Option<Receiver<FilesResult>>,
    screenshot: Option<(u64, PathBuf)>,
    shuffled: HashSet<PathBuf>,
    save_after: Option<Instant>,
    last_save: Instant,
    verified_clock: bool,
}

impl App {
    pub(crate) fn new(
        context: &egui::Context,
        player: Player,
        settings: Preferences,
        settings_path: PathBuf,
        issue: Option<String>,
    ) -> Result<Self, String> {
        let mut settings = settings;
        let models = crate::extensions::MODELS;
        let installed = |i: usize| crate::extensions::component(models[i]).is_file();
        if !installed(settings.caption_model.min(3)) {
            settings.caption_model = [1, 0, 2, 3]
                .into_iter()
                .find(|&i| installed(i))
                .unwrap_or(1);
        }
        let video = Video::new(&player, context)?;
        let mut app = Self {
            extensions: Default::default(),
            folder: None,
            wheel: 0.,
            player,
            video,
            settings,
            settings_path,
            playlist: Vec::new(),
            current: None,
            pending: None,
            phase: Phase::Idle,
            position: 0.0,
            duration: 0.0,
            paused: false,
            launch_opacity: 1.,
            at_end: false,
            tracks: Vec::new(),
            recording: None,
            visual: 0,
            visual_track: 1,
            visual_video: None,
            shortcut: None,
            volume_until: None,
            wallpaper: None,
            decoder: String::new(),
            devices: vec![],
            chapters: vec![],
            device: "auto".into(),
            conversion: None,
            export_status: String::new(),
            pip: None,
            fullscreen: false,
            show_playlist: false,
            show_settings: false,
            tab: 0,
            sound_tab: 0,
            torrent: None,
            effects_due: None,
            sleep: Sleep::Off,
            jump: 0.,
            points: [None; 2],
            capture: None,
            seek_flash: None,
            seek_preview: None,
            last_activity: Instant::now(),
            message: issue,
            notification: None,
            request: None,
            screenshot: None,
            shuffled: HashSet::new(),
            save_after: None,
            last_save: Instant::now(),
            verified_clock: false,
        };
        app.apply_settings();
        if cfg!(windows) && app.settings.update_check {
            app.extensions.download(context, "update");
        }
        app.apply_replay();
        let graph = app.settings.audio.graph();
        if !graph.is_empty() {
            app.command(&["set", "af", &graph]);
        }
        if app.settings.picture != Default::default() {
            app.apply_picture();
        }
        Ok(app)
    }

    pub(crate) fn open_startup_files(&mut self, context: &egui::Context, paths: Vec<PathBuf>) {
        if paths.len() == 3 && paths[0] == Path::new("--torrent-stream") {
            let port = paths[1].to_str().and_then(|s| s.parse::<u16>().ok());
            let token = paths[2].to_str().unwrap_or_default();
            if let Some(port) = port.filter(|v| *v >= 1024)
                && token.len() == 48
                && token.bytes().all(|b| b.is_ascii_hexdigit())
            {
                self.torrent = Some(format!("http://127.0.0.1:{port}/{token}"));
                self.play(context, PathBuf::from("Torrent stream"));
            } else {
                self.message = Some("Invalid torrent session".into());
            }
        } else if !paths.is_empty() {
            self.request = Some(files::background(context, Picker::Open, Some(paths)));
        }
    }

    pub fn ready(&self) -> bool {
        self.phase == Phase::Ready
    }

    pub fn loading(&self) -> bool {
        matches!(self.phase, Phase::Loading { .. } | Phase::Stopping { .. })
    }

    pub fn has_video(&self) -> bool {
        self.ready()
            && self
                .tracks
                .iter()
                .any(|track| track.kind == "video" && track.selected)
    }

    pub fn command(&mut self, args: &[&str]) {
        if let Err(error) = self.player.command(args) {
            self.message = Some(format!("{}: {error}", args.first().unwrap_or(&"Playback")));
        } else if let ["seek", value, mode] = args
            && let Ok(amount) = value.parse::<f64>()
        {
            let delta = if mode.starts_with("absolute") {
                amount - self.position
            } else {
                amount
            };
            self.seek_flash = Some((Instant::now(), delta));
        }
    }

    pub fn set_number(&mut self, name: &str, value: f64) {
        self.command(&["set", name, &value.to_string()]);
    }

    pub fn set_bool(&mut self, name: &str, value: bool) {
        self.command(&["set", name, if value { "yes" } else { "no" }]);
    }

    pub fn caption_style(&mut self) {
        self.command(&[
            "set",
            "sub-color",
            ["#FFFFFF", "#FFE084", "#A7E1FF", "#BEFFBE"][self.settings.subtitle_color.min(3)],
        ]);
        self.command(&[
            "set",
            "sub-back-color",
            if self.settings.subtitle_box {
                "#BD000000"
            } else {
                "#00000000"
            },
        ]);
        self.set_bool("sub-bold", self.settings.subtitle_bold);
        self.set_number("sub-speed", self.settings.subtitle_rate.clamp(0.5, 2.0));
    }
    fn apply_settings(&mut self) {
        self.caption_style();
        self.set_bool("audio-pitch-correction", self.settings.preserve_pitch);
        self.set_number("volume", self.settings.volume);
        self.set_bool("mute", self.settings.mute);
        self.set_number("speed", self.settings.speed);
        self.set_number("audio-delay", self.settings.audio_delay);
        self.set_number("sub-delay", self.settings.subtitle_delay);
        self.set_number("sub-scale", self.settings.subtitle_scale);
        self.set_number("sub-pos", self.settings.subtitle_position);
        self.set_bool("sub-visibility", self.settings.subtitles);
        self.apply_hwdec();
        self.apply_aspect();
    }

    pub fn apply_end_mode(&mut self) {
        let hold = self.settings.hold_last_frame && self.has_video();
        self.set_bool("keep-open", hold);
    }
    pub fn apply_hwdec(&mut self) {
        self.command(&[
            "set",
            "hwdec",
            if self.settings.hwdec && self.visual_video.is_some() {
                "auto-copy"
            } else if self.settings.hwdec {
                "auto-safe"
            } else {
                "no"
            },
        ]);
    }

    pub fn apply_aspect(&mut self) {
        self.command(&[
            "set",
            "video-aspect-override",
            &self.settings.aspect.clone(),
        ]);
    }

    pub fn changed(&mut self, context: &egui::Context) {
        self.save_after = Some(Instant::now() + Duration::from_millis(700));
        context.request_repaint_after(Duration::from_millis(700));
    }

    fn save(&mut self) {
        self.remember();
        self.save_after = None;
        self.last_save = Instant::now();
        if let Err(error) = self.settings.save(&self.settings_path) {
            self.message = Some(format!(
                "Cannot save settings at {}: {error}",
                self.settings_path.display()
            ));
        }
    }

    fn remember(&mut self) {
        if self.ready()
            && self.verified_clock
            && let Some(path) = &self.current
        {
            let position = if self.position >= 2.0
                && (self.duration == 0.0 || self.position < self.duration - 2.0)
            {
                self.position
            } else {
                0.0
            };
            self.settings.record(path, position);
        }
    }

    pub fn open(&mut self, context: &egui::Context, picker: Picker) {
        if self.request.is_none() {
            self.request = Some(files::background(context, picker, None));
        }
    }

    #[cfg(windows)]
    pub fn resolving_files(&self) -> bool {
        self.request.is_some()
    }

    fn resolve_files(&mut self, context: &egui::Context) {
        let files = self.request.as_ref().map(Receiver::try_recv);
        match files {
            Some(Ok((kind, result))) => {
                self.request = None;
                match result {
                    Ok(paths) if !paths.is_empty() => self.add_files(context, kind, paths),
                    Err(error) => self.message = Some(error),
                    _ => {}
                }
            }
            Some(Err(TryRecvError::Disconnected)) => {
                self.request = None;
                self.message = Some("The file picker closed unexpectedly".into());
            }
            _ => {}
        }
    }

    fn add_files(&mut self, context: &egui::Context, kind: Picker, paths: Vec<PathBuf>) {
        if matches!(kind, Picker::Audio) {
            if self.ready() {
                for path in paths {
                    if let Some(path) = path.to_str() {
                        self.command(&["audio-add", path, "select"]);
                    }
                }
            }
            return;
        }
        if matches!(kind, Picker::Subtitle) {
            if self.ready() {
                for path in paths {
                    if let Some(path) = path.to_str() {
                        self.command(&["sub-add", path, "select"]);
                    }
                }
                self.set_bool("sub-visibility", true);
            }
            return;
        }
        let first = paths[0].clone();
        if !matches!(kind, Picker::Add) {
            self.playlist.clear();
            self.shuffled.clear();
        }
        for path in paths {
            if !self.playlist.contains(&path) {
                self.playlist.push(path);
            }
        }
        if !matches!(kind, Picker::Add) || (!self.ready() && !self.loading()) {
            self.play(context, first);
        }
    }

    pub fn play(&mut self, context: &egui::Context, path: PathBuf) {
        if self.loading() {
            self.pending = Some(path);
            return;
        }
        self.begin(context, path, false);
    }
    fn begin(&mut self, context: &egui::Context, path: PathBuf, restart: bool) {
        self.at_end = false;
        self.shortcut = None;
        if self.sleep == Sleep::Current {
            self.sleep = Sleep::Off;
        }
        self.extensions.cancel();
        self.finish_record(context);
        self.clear_visual();
        self.remember();
        let start = if !restart && self.settings.resume {
            self.settings
                .recent
                .iter()
                .find(|entry| entry.path == path)
                .map_or(0.0, |entry| entry.position)
        } else {
            0.0
        }
        .max(0.0);
        if self.points != [None; 2] {
            self.command(&["set", "ab-loop-a", "no"]);
            self.command(&["set", "ab-loop-b", "no"]);
            self.points = [None; 2];
        }
        self.jump = 0.;
        let source = if path == Path::new("Torrent stream") {
            self.torrent.as_deref().map(Path::new).unwrap_or(&path)
        } else {
            &path
        };
        match self.player.load(source, start) {
            Ok(command) => {
                self.current = Some(path.clone());
                self.shuffled.insert(path);
                self.position = start;
                self.duration = 0.0;
                self.tracks.clear();
                self.decoder.clear();
                self.seek_preview = None;
                self.verified_clock = false;
                self.phase = Phase::Loading {
                    command,
                    started: false,
                };
                self.set_bool("pause", false);
                self.last_activity = Instant::now();
                self.changed(context);
            }
            Err(error) => self.message = Some(format!("Cannot open {}: {error}", path.display())),
        }
    }

    pub fn open_recent(&mut self, context: &egui::Context, path: PathBuf) {
        if self.request.is_none() {
            self.request = Some(files::background(context, Picker::Open, Some(vec![path])));
        }
    }

    pub fn stop(&mut self, context: &egui::Context) {
        if self.current.is_some() && !matches!(self.phase, Phase::Stopping { .. }) {
            self.remember();
            self.pending = None;
            match self.player.command(&["stop"]) {
                Ok(command) => self.phase = Phase::Stopping { command },
                Err(error) => self.message = Some(format!("Cannot stop playback: {error}")),
            }
            self.changed(context);
        }
    }

    pub fn remove(&mut self, index: usize) {
        let path = self.playlist.remove(index);
        if self.phase == Phase::Idle && self.current.as_ref() == Some(&path) {
            self.current = None;
        }
        self.shuffled.remove(&path);
        if self.pending.as_ref() == Some(&path) {
            self.pending = None;
        }
    }

    pub fn toggle_shuffle(&mut self) {
        self.settings.shuffle = !self.settings.shuffle;
        self.shuffled.clear();
        if let Some(path) = &self.current {
            self.shuffled.insert(path.clone());
        }
    }

    pub fn next(&mut self, context: &egui::Context, backwards: bool, automatic: bool) {
        let active = self.current.as_ref();
        let next = if automatic && self.settings.repeat == Repeat::One {
            active.cloned()
        } else if self.settings.shuffle && !backwards {
            use rand::seq::IteratorRandom;
            let mut next = self
                .playlist
                .iter()
                .filter(|path| !self.shuffled.contains(*path))
                .choose(&mut rand::rng())
                .cloned();
            if next.is_none() && (self.settings.repeat == Repeat::All || !automatic) {
                self.shuffled.clear();
                next = self
                    .playlist
                    .iter()
                    .filter(|path| Some(*path) != active)
                    .choose(&mut rand::rng())
                    .or_else(|| self.playlist.first())
                    .cloned();
            }
            next
        } else {
            let index = active.and_then(|path| self.playlist.iter().position(|item| item == path));
            match (index, backwards) {
                (Some(index), true) => index
                    .checked_sub(1)
                    .and_then(|i| self.playlist.get(i))
                    .or_else(|| {
                        if self.settings.repeat == Repeat::All {
                            self.playlist.last()
                        } else {
                            None
                        }
                    }),
                (Some(index), false) => self.playlist.get(index + 1).or_else(|| {
                    if self.settings.repeat == Repeat::All {
                        self.playlist.first()
                    } else {
                        None
                    }
                }),
                (None, _) => self.playlist.first(),
            }
            .cloned()
        };
        if let Some(path) = next {
            self.play(context, path);
        }
    }

    pub fn toggle_pip(&mut self, ctx: &egui::Context) {
        use egui::{ViewportCommand as V, WindowLevel as Level, vec2};
        self.last_activity = Instant::now();
        if let Some((size, pos, max)) = self.pip.take() {
            ctx.send_viewport_cmd(V::WindowLevel(Level::Normal));
            ctx.send_viewport_cmd(V::Maximized(false));
            ctx.send_viewport_cmd(V::MinInnerSize(vec2(560., 360.)));
            ctx.send_viewport_cmd(V::InnerSize(size));
            if let Some(pos) = pos {
                ctx.send_viewport_cmd(V::OuterPosition(pos));
            }
            if max {
                ctx.send_viewport_cmd(V::Maximized(true));
            }
        } else if self.has_video() {
            let max = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
            self.pip = Some((
                self.settings.size.into(),
                self.settings.position.map(Into::into),
                max,
            ));
            self.show_playlist = false;
            self.show_settings = false;
            self.capture = None;
            if self.fullscreen {
                self.fullscreen(ctx, false);
            }
            ctx.send_viewport_cmd(V::Maximized(false));
            ctx.send_viewport_cmd(V::MinInnerSize(vec2(320., 180.)));
            ctx.send_viewport_cmd(V::InnerSize(vec2(480., 270.)));
            ctx.send_viewport_cmd(V::WindowLevel(Level::AlwaysOnTop));
        }
    }
    pub fn fullscreen(&mut self, context: &egui::Context, value: bool) {
        if value && self.pip.is_some() {
            self.toggle_pip(context);
        }
        self.fullscreen = value;
        self.last_activity = Instant::now();
        context.send_viewport_cmd(ViewportCommand::Fullscreen(value));
    }

    pub fn screenshot(&mut self) {
        if !self.has_video() || self.screenshot.is_some() {
            return;
        }
        let directory = self.settings_path.with_file_name("screenshots");
        if let Err(error) = std::fs::create_dir_all(&directory) {
            self.message = Some(format!("Cannot create the screenshot folder: {error}"));
            return;
        }
        let timestamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis();
        let path = directory.join(format!("alara-{timestamp}.png"));
        let Some(name) = path.to_str() else {
            self.message = Some("The screenshot path is not UTF-8".into());
            return;
        };
        match self
            .player
            .command(&["screenshot-to-file", name, "subtitles"])
        {
            Ok(id) => self.screenshot = Some((id, path)),
            Err(error) => self.message = Some(format!("Cannot capture screenshot: {error}")),
        }
    }

    pub fn flash_volume(&mut self) {
        let duration = Duration::from_millis(1050);
        self.volume_until = Some(Instant::now() + duration);
    }

    pub fn action(&mut self, context: &egui::Context, action: Action) {
        match action {
            Action::Step if self.has_video() => self.command(&["frame-step"]),
            Action::StepBack if self.has_video() => self.command(&["frame-back-step"]),
            Action::Next => self.next(context, false, false),
            Action::EndQueue => {
                if self.ready() || matches!(self.phase, Phase::Loading { .. }) {
                    self.stop(context);
                } else if !self.loading()
                    && let Some(path) = self.playlist.first().cloned()
                {
                    self.shuffled.clear();
                    self.begin(context, path, true);
                }
            }
            Action::Play if self.ready() && self.at_end => {
                self.command(&["seek", "0", "absolute+exact"]);
                self.set_bool("pause", false);
                self.at_end = false;
                self.seek_flash = None;
            }
            Action::Play if self.ready() => self.command(&["cycle", "pause"]),
            Action::Play if !self.loading() => {
                if let Some(path) = self
                    .current
                    .clone()
                    .filter(|path| self.playlist.contains(path))
                {
                    self.play(context, path);
                } else {
                    self.next(context, false, false);
                }
            }
            Action::Back if self.ready() => self.command(&["seek", "-5", "relative+exact"]),
            Action::Forward if self.ready() => self.command(&["seek", "5", "relative+exact"]),
            Action::FarBack if self.ready() => self.command(&["seek", "-30", "relative+exact"]),
            Action::FarForward if self.ready() => self.command(&["seek", "30", "relative+exact"]),
            Action::Louder | Action::Quieter => {
                self.flash_volume();
                let step = if action == Action::Louder { 5.0 } else { -5.0 };
                self.set_number("volume", (self.settings.volume + step).clamp(0.0, 200.0));
            }
            Action::Fullscreen => self.fullscreen(context, !self.fullscreen),
            Action::ExitFullscreen => {
                if self.pip.is_some() {
                    self.toggle_pip(context);
                } else if !crate::ui::dismiss_menu(context) && self.fullscreen {
                    self.fullscreen(context, false);
                }
            }
            Action::Mute => {
                self.flash_volume();
                self.command(&["cycle", "mute"]);
            }
            Action::Subtitles => self.command(&["cycle", "sub-visibility"]),
            Action::AudioTrack if self.ready() => {
                if self.visual != 0 {
                    self.visualize(0);
                }
                self.command(&["cycle", "aid"]);
            }
            Action::SubtitleTrack if self.ready() => {
                self.set_bool("sub-visibility", true);
                self.command(&["cycle", "sid"]);
            }
            Action::Open => self.open(context, Picker::Open),
            Action::Folder => self.open(context, Picker::Folder),
            Action::Screenshot => self.screenshot(),
            Action::Exit => context.send_viewport_cmd(ViewportCommand::Close),
            Action::Faster | Action::Slower => {
                let step = if action == Action::Faster { 0.1 } else { -0.1 };
                self.set_number("speed", (self.settings.speed + step).clamp(0.25, 4.0));
            }
            Action::NormalSpeed => self.set_number("speed", 1.0),
            _ => {}
        }
        if matches!(
            action,
            Action::Louder
                | Action::Quieter
                | Action::Mute
                | Action::Subtitles
                | Action::Faster
                | Action::Slower
                | Action::NormalSpeed
        ) {
            self.changed(context);
        }
    }

    fn read_keys(&mut self, context: &egui::Context) {
        let keys: Vec<_> = context.input(|input| {
            input
                .events
                .iter()
                .filter_map(Binding::from_event)
                .collect()
        });
        for (key, repeat) in keys {
            if let Some(action) = self.capture {
                if repeat {
                    continue;
                }
                key.consume(context);
                if key.key.0 == egui::Key::Escape
                    && !key.ctrl
                    && !key.alt
                    && !key.shift
                    && action != Action::ExitFullscreen
                {
                    self.capture = None;
                    break;
                }
                if let Some((&other, _)) = self
                    .settings
                    .shortcuts
                    .iter()
                    .find(|entry| *entry.0 != action && *entry.1 == key)
                {
                    self.message = Some(format!(
                        "{key} is already assigned to {}.",
                        hotkeys::label(other)
                    ));
                } else {
                    self.settings.shortcuts.insert(action, key);
                    self.capture = None;
                    self.message = None;
                    self.changed(context);
                }
                break;
            }
            if !self.show_settings
                && let Some((&action, _)) =
                    self.settings.shortcuts.iter().find(|entry| *entry.1 == key)
                && (!repeat || hotkeys::can_repeat(action))
            {
                key.consume(context);
                use Action::*;
                let label = match action {
                    Louder | Quieter | Mute => {
                        self.shortcut = None;
                        None
                    }
                    Open | Folder | Exit | Fullscreen | ExitFullscreen | EndQueue => {
                        self.last_activity = Instant::now();
                        None
                    }
                    _ if !self.ready() => None,
                    Back => Some("−5 s".into()),
                    Forward => Some("+5 s".into()),
                    FarBack => Some("−30 s".into()),
                    FarForward => Some("+30 s".into()),
                    Next => None,
                    Play if self.at_end => Some("Replay".into()),
                    Play => Some(if self.paused { "Play" } else { "Pause" }.into()),
                    Step | StepBack if !self.has_video() => None,
                    Step => Some("+1 frame".into()),
                    StepBack => Some("−1 frame".into()),
                    Subtitles => Some(
                        if self.settings.subtitles {
                            "Subtitles off"
                        } else {
                            "Subtitles on"
                        }
                        .into(),
                    ),
                    AudioTrack => Some("Next audio track".into()),
                    SubtitleTrack => Some("Next subtitle track".into()),
                    Faster | Slower | NormalSpeed => {
                        let speed = match action {
                            Faster => self.settings.speed + 0.1,
                            Slower => self.settings.speed - 0.1,
                            _ => 1.,
                        };
                        Some(format!("{:.2}×", speed.clamp(0.25, 4.)))
                    }
                    Screenshot => None,
                };
                if let Some(label) = label {
                    let delay = Duration::from_millis(950);
                    self.shortcut = Some((label, Instant::now() + delay));
                }
                self.action(context, action);
                if matches!(action, Back | Forward | FarBack | FarForward) {
                    // Keyboard seeks already have a standalone badge.
                    self.seek_flash = None;
                }
            }
        }
    }

    fn event(&mut self, context: &egui::Context, event: mpv::Event) {
        match event {
            mpv::Event::Started => {
                if let Phase::Loading { started, .. } = &mut self.phase {
                    *started = true;
                }
            }
            mpv::Event::Loaded if matches!(self.phase, Phase::Loading { .. }) => {
                self.extensions.pending = true;
                self.phase = Phase::Ready;
                self.apply_end_mode();
                if let Some(path) = &self.current {
                    self.settings.record(path, self.position);
                }
                self.changed(context);
                if let Some(path) = self.pending.take() {
                    self.play(context, path);
                }
            }
            mpv::Event::End { eof, error } => {
                self.extensions.cancel();
                self.extensions.pending = false;
                if matches!(self.phase, Phase::Loading { started: false, .. }) {
                    return;
                }
                self.finish_record(context);
                self.clear_visual();
                let sleep = self.sleep == Sleep::Current;
                if sleep {
                    self.sleep = Sleep::Off;
                }
                let advance = eof && self.ready();
                if advance && let Some(path) = &self.current {
                    self.settings.record(path, 0.0);
                }
                self.phase = Phase::Idle;
                self.position = 0.0;
                self.duration = 0.0;
                self.tracks.clear();
                self.seek_preview = None;
                if let Some(error) = error {
                    self.message = Some(format!("{}: {error}", self.title()));
                } else if advance && !sleep {
                    self.next(context, false, true);
                }
                if self.phase == Phase::Idle
                    && let Some(path) = self.pending.take()
                {
                    self.play(context, path);
                }
                if self.phase == Phase::Idle && self.playlist.is_empty() {
                    self.current = None;
                }
                self.changed(context);
            }
            mpv::Event::Property(property) => match property {
                Property::Position(value) if self.ready() => {
                    self.position = value.max(0.0);
                    self.verified_clock = true;
                }
                Property::Duration(value) => self.duration = value.max(0.0),
                Property::Paused(value) => self.paused = value,
                Property::AtEnd(value) => {
                    self.at_end =
                        value && self.ready() && self.settings.hold_last_frame && self.has_video();
                    if self.at_end && self.sleep == Sleep::Current {
                        self.sleep = Sleep::Off;
                    }
                }
                Property::Volume(value) => self.settings.volume = value,
                Property::Muted(value) => self.settings.mute = value,
                Property::Speed(value) => self.settings.speed = value,
                Property::Subtitles(value) => self.settings.subtitles = value,
                Property::Tracks(tracks) => {
                    let video = self.has_video();
                    self.tracks = tracks;
                    if video != self.has_video() {
                        self.apply_end_mode();
                    }
                }
                Property::Devices(v) => {
                    if self.settings.pause_disconnect
                        && self.ready()
                        && !self.paused
                        && self.devices.iter().any(|old| {
                            let name = old.title.to_ascii_lowercase();
                            let relevant = if self.device == "auto" {
                                ["headphone", "headset", "earbud", "airpod"]
                                    .iter()
                                    .any(|s| name.contains(s))
                            } else {
                                old.kind == self.device
                            };
                            relevant && !v.iter().any(|new| new.kind == old.kind)
                        })
                    {
                        self.set_bool("pause", true);
                        self.notice(context, "Audio device disconnected · paused".into());
                    }
                    self.devices = v;
                }
                Property::Chapters(v) => self.chapters = v,
                Property::Decoder(name) => self.decoder = name,
                _ => {}
            },
            mpv::Event::Reply { id, error } => {
                if self.wallpaper == Some(id) {
                    self.wallpaper = None;
                    if error.is_none() {
                        match wallpaper(&self.settings_path.with_file_name("Alara-wallpaper.png")) {
                            Ok(note) => self.notice(context, note.into()),
                            Err(e) => self.message = Some(e),
                        }
                    }
                }
                if self.screenshot.as_ref().is_some_and(|entry| entry.0 == id)
                    && let Some((_, path)) = self.screenshot.take()
                {
                    if let Some(error) = error {
                        self.message = Some(format!("Cannot capture screenshot: {error}"));
                    } else {
                        let until = Instant::now() + Duration::from_secs(4);
                        self.notification = Some((format!("Saved {}", path.display()), until));
                        context.request_repaint_after(Duration::from_secs(4));
                    }
                } else if let Some(error) = error {
                    self.message = Some(format!("Playback command failed: {error}"));
                    if matches!(self.phase, Phase::Stopping { command } if command == id) {
                        self.phase = Phase::Ready;
                    }
                    if matches!(self.phase, Phase::Loading { command, .. } if command == id) {
                        self.phase = Phase::Idle;
                        if let Some(path) = self.pending.take() {
                            self.play(context, path);
                        }
                    }
                }
            }
            mpv::Event::Overflow => self.message = Some(
                "The playback engine dropped events. Reopen the file if controls stop responding."
                    .into(),
            ),
            _ => {}
        }
    }

    pub fn title(&self) -> String {
        self.current
            .as_deref()
            .map_or_else(|| NAME.into(), file_name)
    }

    fn dropped(&mut self, context: &egui::Context) {
        let paths: Vec<_> = context.input(|input| {
            input
                .raw
                .dropped_files
                .iter()
                .filter_map(|file| file.path.clone())
                .collect()
        });
        if paths.is_empty() {
            return;
        }
        if self.request.is_some() {
            self.message = Some("Finish the current file selection before dropping files".into());
            return;
        }
        let kind = if self.ready()
            && paths
                .iter()
                .all(|path| files::extension_matches(path, files::SUBTITLES))
        {
            Picker::Subtitle
        } else {
            Picker::Open
        };
        self.request = Some(files::background(context, kind, Some(paths)));
    }
}

impl App {
    pub(crate) fn update(&mut self, context: &egui::Context, brand: &Brand) {
        if let Some(error) = self.video.take_error() {
            self.message = Some(error);
        }
        while let Some(event) = self.player.event() {
            self.event(context, event);
        }
        if self.pip.is_some() && !self.loading() && !self.has_video() {
            self.toggle_pip(context);
        }
        context.input(|input| {
            let viewport = input.viewport();
            if self.pip.is_none()
                && !self.fullscreen
                && viewport.maximized != Some(true)
                && viewport.minimized != Some(true)
            {
                if let Some(rect) = viewport.inner_rect.filter(|rect| rect.is_positive()) {
                    self.settings.size = [rect.width(), rect.height()];
                }
                if let Some(rect) = viewport.outer_rect {
                    self.settings.position = Some([rect.left(), rect.top()]);
                }
            }
            if input
                .events
                .iter()
                .any(|event| matches!(event, egui::Event::PointerMoved(_)))
                || input.pointer.any_pressed()
                || input.pointer.any_released()
                || ((self.show_settings || self.show_playlist)
                    && input.raw_scroll_delta != egui::Vec2::ZERO)
            {
                self.last_activity = Instant::now();
            }
        });
        if let Some(task) = &self.conversion {
            match task.try_recv() {
                Ok(msg) => {
                    self.notice(context, msg.clone());
                    self.export_status = msg;
                    self.conversion = None;
                }
                Err(TryRecvError::Disconnected) => {
                    self.export_status = "Export worker stopped".into();
                    self.conversion = None;
                }
                _ => {}
            }
        }
        self.resolve_files(context);
        self.dropped(context);
        self.read_keys(context);
        crate::extensions::poll(self, context);
        crate::extensions::schedule(self, context);
        crate::ui::draw(self, context, brand);
        let now = Instant::now();
        if let Some(due) = self.effects_due {
            if now >= due {
                self.effects_due = None;
                self.apply_replay();
                self.command(&["set", "af", &self.settings.audio.graph()]);
            } else {
                context.request_repaint_after(due - now);
            }
        }
        if let Sleep::Minutes(_, due) = self.sleep {
            if now >= due {
                self.sleep = Sleep::Off;
                self.set_bool("pause", true);
            } else {
                context.request_repaint_after(due - now);
            }
        }
        if self.save_after.is_some_and(|time| now >= time)
            || (self.ready()
                && !self.paused
                && now.duration_since(self.last_save) >= Duration::from_secs(15))
        {
            self.save();
        } else if let Some(time) = self.save_after {
            context.request_repaint_after((time - now).max(Duration::from_millis(10)));
        }
    }

    pub(crate) fn on_exit(&mut self, gl: Option<&glow::Context>) {
        self.extensions.cancel();
        self.save();
        self.video.close(gl);
    }
}

pub(crate) fn file_name(path: &Path) -> String {
    path.file_name()
        .unwrap_or(path.as_os_str())
        .to_string_lossy()
        .into_owned()
}

impl App {
    pub fn apply_picture(&mut self) {
        let v = self.settings.picture.clone();
        for (name, val) in [
            ("brightness", v.brightness),
            ("contrast", v.contrast),
            ("saturation", if v.gray { -100. } else { v.saturation }),
            ("hue", v.hue),
            ("gamma", v.gamma),
        ] {
            self.set_number(name, val.clamp(-100., 100.));
        }
        self.set_number("video-zoom", v.zoom.clamp(-1., 2.));
        self.set_number("video-rotate", (90 * (v.rotate % 4)) as f64);
        self.command(&[
            "set",
            "deinterlace",
            if v.deinterlace { "yes" } else { "auto" },
        ]);
        let mut f = Vec::<String>::new();
        if v.crop > 0. {
            let scale = 1. - v.crop.clamp(0., 40.) / 100.;
            f.push(format!("crop=trunc(iw*{scale}/2)*2:trunc(ih*{scale}/2)*2"))
        }
        for (enabled, name) in [
            (v.flip, "vflip"),
            (v.mirror, "hflip"),
            (v.negative, "negate"),
            (v.denoise, "hqdn3d"),
            (
                v.sepia,
                "colorchannelmixer=.393:.769:.189:0:.349:.686:.168:0:.272:.534:.131",
            ),
        ] {
            if enabled {
                f.push(name.into())
            }
        }
        if v.sharpen > 0. {
            f.push(format!("unsharp=5:5:{}", v.sharpen.min(2.)))
        }
        let filter = if f.is_empty() {
            String::new()
        } else {
            format!("lavfi=[{}]", f.join(","))
        };
        self.command(&["set", "vf", &filter]);
    }
}

impl App {
    fn apply_replay(&mut self) {
        let a = &self.settings.audio;
        self.command(&[
            "set",
            "replaygain",
            if a.bypass {
                "no"
            } else {
                ["no", "track", "album"][a.replay.min(2)]
            },
        ]);
    }
    pub fn save_playlist(&mut self, ctx: &egui::Context) {
        let dir = self.settings_path.with_file_name("playlists");
        let list = self.playlist.clone();
        let (tx, rx) = std::sync::mpsc::channel();
        self.conversion = Some(rx);
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let save = || -> std::io::Result<String> {
                use std::io::Write;
                std::fs::create_dir_all(&dir)?;
                let path = dir.join(format!("Alara-{}.m3u8", rand::random::<u64>()));
                let mut file = std::fs::File::create_new(&path)?;
                writeln!(file, "#EXTM3U")?;
                for item in list {
                    if item.is_absolute() && !item.to_string_lossy().contains(['\r', '\n']) {
                        writeln!(file, "{}", item.display())?;
                    }
                }
                Ok(format!("Saved {}", path.display()))
            };
            let _ = tx.send(save().unwrap_or_else(|e| e.to_string()));
            ctx.request_repaint();
        });
    }
    pub fn export(&mut self, ctx: &egui::Context, ext: &'static str) {
        let Some(input) = self.current.clone().filter(|p| p.is_absolute()) else {
            return;
        };
        if self.conversion.is_some() || self.extensions.updating {
            return;
        }
        self.convert(ctx, input, ext, self.points, "exports");
    }
    fn convert(
        &mut self,
        ctx: &egui::Context,
        input: PathBuf,
        ext: &'static str,
        points: [Option<f64>; 2],
        directory: &str,
    ) {
        let folder = self.settings_path.with_file_name(directory);
        let ctx = ctx.clone();
        let (tx, rx) = std::sync::mpsc::channel();
        self.conversion = Some(rx);
        self.export_status = "Exporting… Keep Alara open until complete.".into();
        std::thread::spawn(move || {
            let convert = || -> Result<String, String> {
                std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
                let output = folder.join(format!("Alara-{}.{ext}", rand::random::<u64>()));
                #[cfg(windows)]
                let mut cmd = {
                    use std::os::windows::process::CommandExt;
                    let path = std::env::current_exe()
                        .map_err(|e| e.to_string())?
                        .with_file_name("ffmpeg.exe");
                    if !path.is_file() {
                        return Err("Place ffmpeg.exe beside alara.exe for conversion.".into());
                    }
                    let mut tool = std::process::Command::new(path);
                    tool.creation_flags(0x08000000);
                    tool
                };
                #[cfg(not(windows))]
                let mut cmd = std::process::Command::new("ffmpeg");
                cmd.args([
                    "-nostdin",
                    "-n",
                    "-loglevel",
                    "error",
                    "-protocol_whitelist",
                    "file",
                ]);
                if let [Some(a), Some(b)] = points {
                    cmd.args(["-ss", &a.to_string(), "-t", &(b - a).to_string()]);
                }
                cmd.arg("-i").arg(input);
                match ext {
                    "mkv" => cmd.args(["-map", "0:v?", "-map", "0:a?", "-c", "copy"]),
                    "mp4" => cmd.args([
                        "-c:v",
                        "libx264",
                        "-preset",
                        "veryfast",
                        "-threads",
                        "2",
                        "-c:a",
                        "aac",
                        "-movflags",
                        "+faststart",
                    ]),
                    _ => cmd.arg("-vn"),
                };
                let status = cmd.arg(&output).status().map_err(|e| e.to_string())?;
                if status.success() {
                    Ok(format!("Saved {}", output.display()))
                } else {
                    Err("Export failed. Check the source, codecs and available disk space.".into())
                }
            };
            let _ = tx.send(convert().unwrap_or_else(|e| e));
            ctx.request_repaint();
        });
    }
}

impl App {
    pub fn notice(&mut self, ctx: &egui::Context, msg: String) {
        let delay = Duration::from_secs(3);
        self.notification = Some((msg, Instant::now() + delay));
        ctx.request_repaint_after(delay);
    }
    pub fn finish_record(&mut self, ctx: &egui::Context) {
        let Some(start) = self.recording.take() else {
            return;
        };
        if self.position <= start || self.conversion.is_some() {
            self.message =
                Some("Recording needs an end position after its start and a free exporter.".into());
            return;
        }
        if let Some(input) = self.current.clone() {
            self.convert(
                ctx,
                input,
                if self.tracks.iter().any(|t| t.kind == "video" && t.selected) {
                    "mp4"
                } else {
                    "flac"
                },
                [Some(start), Some(self.position)],
                "recordings",
            );
            self.notice(ctx, "Saving clip to recordings…".into());
        }
    }
    pub fn set_wallpaper(&mut self) {
        let path = self.settings_path.with_file_name("Alara-wallpaper.png");
        if let Some(name) = path.to_str() {
            match self.player.command(&["screenshot-to-file", name, "video"]) {
                Ok(id) => self.wallpaper = Some(id),
                Err(e) => self.message = Some(e),
            }
        }
    }
    fn clear_visual(&mut self) {
        if self.visual != 0 {
            self.command(&["set", "lavfi-complex", ""]);
            self.visual = 0;
            if let Some(id) = self.visual_video.take() {
                self.apply_hwdec();
                if self.ready() {
                    self.command(&["set", "vid", &id.to_string()]);
                }
            }
        }
    }
    pub fn visualize(&mut self, mode: usize) {
        if mode == 0 {
            if self.visual == 0 {
                return;
            }
            self.clear_visual();
            self.command(&["set", "aid", &self.visual_track.to_string()]);
            return;
        }
        let Some(track) = self
            .tracks
            .iter()
            .find(|t| t.kind == "audio" && t.selected)
            .or_else(|| self.tracks.iter().find(|t| t.kind == "audio"))
        else {
            return;
        };
        if self.visual == 0 {
            self.visual_track = track.id;
            self.visual_video = self
                .tracks
                .iter()
                .find(|t| t.kind == "video" && t.selected)
                .map(|t| t.id);
            if self.visual_video.is_some() {
                self.apply_hwdec();
            }
        }
        let size = if self.visual_video.is_some() {
            "320x80"
        } else {
            "960x540"
        };
        let filter = match mode {
            1 => format!("showfreqs=s={size}:rate=25:mode=bar:fscale=log:colors=0xACD9FF|0xFFFFFF"),
            2 => format!("showwaves=s={size}:rate=25:mode=cline:colors=0xACD9FF|0xFFFFFF"),
            _ => format!("showspectrum=s={size}:slide=scroll:color=intensity:scale=log:fps=25"),
        };
        let mut graph = format!(
            "[aid{}]asplit[ao][analysis];[analysis]{filter}",
            self.visual_track
        );
        if let Some(id) = self.visual_video {
            let width = self
                .tracks
                .iter()
                .find(|t| t.kind == "video" && t.id == id)
                .map(|t| t.width)
                .filter(|v| *v > 0)
                .unwrap_or(960);
            let w = (width / 4).clamp(80, 640) / 8 * 8;
            graph.push_str(&format!(",scale={w}:{},format=yuva420p,colorchannelmixer=aa=0.8[meter];[vid{id}][meter]overlay=x=W-w-W*0.03:y=H-h-H*0.18:eof_action=pass:repeatlast=0[vo]",w/4));
        } else {
            graph.push_str(",format=yuv420p[vo]");
        }
        self.command(&["set", "lavfi-complex", &graph]);
        self.visual = mode;
    }
}

#[cfg(windows)]
fn wallpaper(path: &Path) -> Result<&'static str, String> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        SPI_SETDESKWALLPAPER, SPIF_SENDCHANGE, SPIF_UPDATEINIFILE, SystemParametersInfoW,
    };
    let mut wide: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
    // The PNG has been written by mpv. The UTF-16 buffer lives through this call.
    if unsafe {
        SystemParametersInfoW(
            SPI_SETDESKWALLPAPER,
            0,
            wide.as_mut_ptr().cast(),
            SPIF_UPDATEINIFILE | SPIF_SENDCHANGE,
        )
    } == 0
    {
        Err(std::io::Error::last_os_error().to_string())
    } else {
        Ok("Windows wallpaper updated")
    }
}
#[cfg(not(windows))]
fn wallpaper(_: &Path) -> Result<&'static str, String> {
    Ok("Saved Alara-wallpaper.png beside settings")
}
