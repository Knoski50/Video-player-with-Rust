use crate::hotkeys::{self, Action, Binding};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs, io,
    path::{Path, PathBuf},
};

#[derive(Clone, Copy, Default, Deserialize, PartialEq, Serialize)]
pub(crate) enum Repeat {
    #[default]
    Off,
    One,
    All,
}

impl Repeat {
    pub fn label(self) -> &'static str {
        match self {
            Self::Off => "Off",
            Self::One => "One",
            Self::All => "All",
        }
    }
}

#[derive(Clone, Deserialize, Serialize)]
pub(crate) struct Recent {
    pub path: PathBuf,
    pub position: f64,
}

#[derive(Deserialize, Serialize)]
#[serde(default)]
pub(crate) struct Preferences {
    pub volume: f64,
    pub update_check: bool,
    pub caption_model: usize,
    pub auto_cc: bool,
    pub translate_cc: bool,
    pub audio: crate::effects::Audio,
    pub picture: crate::effects::Picture,
    pub bookmarks: BTreeMap<PathBuf, Vec<f64>>,
    pub mute: bool,
    pub speed: f64,
    pub audio_delay: f64,
    pub subtitle_color: usize,
    pub subtitle_box: bool,
    pub subtitle_bold: bool,
    pub subtitle_rate: f64,
    pub preserve_pitch: bool,
    pub subtitle_delay: f64,
    pub subtitle_scale: f64,
    pub subtitle_position: f64,
    pub subtitles: bool,
    pub hwdec: bool,
    pub auto_hide: bool,
    pub system_media: bool,
    pub hide_title: bool,
    pub prevent_sleep: bool,
    pub pause_disconnect: bool,
    pub hover_submenus: bool,
    pub startup_animation: bool,
    pub reduce_motion: bool,
    pub resume: bool,
    pub hold_last_frame: bool,
    pub aspect: String,
    pub repeat: Repeat,
    pub shuffle: bool,
    pub size: [f32; 2],
    pub position: Option<[f32; 2]>,
    pub recent: Vec<Recent>,
    pub shortcuts: BTreeMap<Action, Binding>,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            volume: 100.0,
            update_check: false,
            caption_model: 1,
            auto_cc: false,
            translate_cc: false,
            audio: Default::default(),
            picture: Default::default(),
            bookmarks: Default::default(),
            mute: false,
            speed: 1.0,
            audio_delay: 0.0,
            subtitle_color: 0,
            subtitle_box: false,
            subtitle_bold: false,
            subtitle_rate: 1.,
            preserve_pitch: true,
            subtitle_delay: 0.0,
            subtitle_scale: 1.0,
            subtitle_position: 100.0,
            subtitles: true,
            hwdec: true,
            auto_hide: true,
            system_media: false,
            hide_title: true,
            prevent_sleep: true,
            pause_disconnect: false,
            hover_submenus: true,
            startup_animation: true,
            reduce_motion: false,
            resume: true,
            hold_last_frame: false,
            aspect: "-1".into(),
            repeat: Repeat::Off,
            shuffle: false,
            size: [1120.0, 630.0],
            position: None,
            recent: Vec::new(),
            shortcuts: hotkeys::defaults(),
        }
    }
}

impl Preferences {
    pub(crate) fn load(path: &Path) -> (Self, Option<String>) {
        let mut settings: Self = match fs::read(path) {
            Ok(bytes) => match serde_json::from_slice(&bytes) {
                Ok(settings) => settings,
                Err(err) => {
                    return (
                        Self::default(),
                        Some(format!("Settings could not be read: {err}")),
                    );
                }
            },
            Err(err) if err.kind() == io::ErrorKind::NotFound => return (Self::default(), None),
            Err(err) => {
                return (
                    Self::default(),
                    Some(format!("Settings could not be opened: {err}")),
                );
            }
        };
        let defaults = hotkeys::defaults();
        for (&action, &binding) in &defaults {
            if !settings.shortcuts.contains_key(&action) {
                let available = std::iter::once(binding)
                    .chain(
                        [
                            eframe::egui::Key::F6,
                            eframe::egui::Key::F7,
                            eframe::egui::Key::F8,
                            eframe::egui::Key::F9,
                        ]
                        .into_iter()
                        .map(|key| Binding {
                            key: crate::hotkeys::StringKey(key),
                            ctrl: true,
                            shift: true,
                            alt: true,
                        }),
                    )
                    .find(|b| !settings.shortcuts.values().any(|used| used == b))
                    .unwrap_or(binding);
                settings.shortcuts.insert(action, available);
            }
        }
        let mut used = Vec::new();
        for binding in settings.shortcuts.values() {
            if used.contains(binding) {
                settings.shortcuts = defaults;
                return (
                    settings,
                    Some("Conflicting saved shortcuts were reset".into()),
                );
            }
            used.push(*binding);
        }
        settings.volume = settings.volume.clamp(0.0, 200.0);
        settings.speed = settings.speed.clamp(0.25, 4.0);
        settings.subtitle_scale = settings.subtitle_scale.clamp(0.5, 3.0);
        settings.subtitle_position = settings.subtitle_position.clamp(0.0, 150.0);
        settings.size = [
            settings.size[0].clamp(520.0, 7680.0),
            settings.size[1].clamp(340.0, 4320.0),
        ];
        settings.recent.truncate(40);
        (settings, None)
    }

    pub(crate) fn save(&self, path: &Path) -> io::Result<()> {
        let temp = path.with_extension("json.tmp");
        let mut file = fs::File::create(&temp)?;
        serde_json::to_writer_pretty(&mut file, self)?;
        file.sync_all()?;
        drop(file);
        fs::rename(temp, path)
    }

    pub(crate) fn record(&mut self, path: &Path, position: f64) {
        if !path.is_absolute() {
            return;
        }
        self.recent.retain(|entry| entry.path != path);
        self.recent.insert(
            0,
            Recent {
                path: path.to_owned(),
                position,
            },
        );
        self.recent.truncate(40);
    }
}
