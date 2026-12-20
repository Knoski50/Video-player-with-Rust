use eframe::egui::{self, Key};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, fmt};

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum Action {
    Play,
    Step,
    StepBack,
    Next,
    EndQueue,
    Back,
    Forward,
    FarBack,
    FarForward,
    Louder,
    Quieter,
    Fullscreen,
    ExitFullscreen,
    Mute,
    Subtitles,
    AudioTrack,
    SubtitleTrack,
    Open,
    Folder,
    Screenshot,
    Exit,
    Faster,
    Slower,
    NormalSpeed,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub(crate) struct Binding {
    pub key: StringKey,
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct StringKey(pub Key);

impl Serialize for StringKey {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.0.name())
    }
}

impl<'de> Deserialize<'de> for StringKey {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let name = String::deserialize(deserializer)?;
        Key::from_name(&name)
            .map(Self)
            .ok_or_else(|| serde::de::Error::custom("Unknown key"))
    }
}

impl Binding {
    const fn new(key: Key, ctrl: bool, shift: bool) -> Self {
        Self {
            key: StringKey(key),
            ctrl,
            shift,
            alt: false,
        }
    }

    pub(crate) fn from_event(event: &egui::Event) -> Option<(Self, bool)> {
        let egui::Event::Key {
            key,
            modifiers,
            pressed: true,
            repeat,
            ..
        } = event
        else {
            return None;
        };
        if modifiers.mac_cmd {
            return None;
        }
        let plus = *key == Key::Plus || (*key == Key::Equals && modifiers.shift);
        Some((
            Self {
                key: StringKey(if plus { Key::Plus } else { *key }),
                ctrl: modifiers.ctrl,
                shift: modifiers.shift && !plus,
                alt: modifiers.alt,
            },
            *repeat,
        ))
    }

    pub(crate) fn consume(self, context: &egui::Context) {
        // A focused egui button can also activate from Space or Enter. Let
        // the player action or the binding editor own the captured key press.
        context.input_mut(|input| {
            input
                .events
                .retain(|event| Self::from_event(event).is_none_or(|(binding, _)| binding != self));
        });
    }
}

impl fmt::Display for Binding {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (enabled, name) in [
            (self.ctrl, "Ctrl"),
            (self.shift, "Shift"),
            (self.alt, "Alt"),
        ] {
            if enabled {
                write!(f, "{name} + ")?;
            }
        }
        f.write_str(self.key.0.symbol_or_name())
    }
}

pub(crate) const SHORTCUTS: &[(Action, &str, Binding)] = &[
    (
        Action::Step,
        "Next frame",
        Binding::new(Key::Period, false, false),
    ),
    (
        Action::StepBack,
        "Previous frame",
        Binding::new(Key::Comma, false, false),
    ),
    (
        Action::Next,
        "Next playlist item",
        Binding::new(Key::N, false, false),
    ),
    (
        Action::EndQueue,
        "End / restart playlist",
        Binding::new(Key::End, false, false),
    ),
    (
        Action::Play,
        "Play / pause",
        Binding::new(Key::Space, false, false),
    ),
    (
        Action::Back,
        "Seek back 5 seconds",
        Binding::new(Key::ArrowLeft, false, false),
    ),
    (
        Action::Forward,
        "Seek forward 5 seconds",
        Binding::new(Key::ArrowRight, false, false),
    ),
    (
        Action::FarBack,
        "Seek back 30 seconds",
        Binding::new(Key::ArrowLeft, true, false),
    ),
    (
        Action::FarForward,
        "Seek forward 30 seconds",
        Binding::new(Key::ArrowRight, true, false),
    ),
    (
        Action::Louder,
        "Increase volume",
        Binding::new(Key::ArrowUp, false, false),
    ),
    (
        Action::Quieter,
        "Decrease volume",
        Binding::new(Key::ArrowDown, false, false),
    ),
    (
        Action::Fullscreen,
        "Toggle fullscreen",
        Binding::new(Key::F, false, false),
    ),
    (
        Action::ExitFullscreen,
        "Exit fullscreen",
        Binding::new(Key::Escape, false, false),
    ),
    (Action::Mute, "Mute", Binding::new(Key::M, false, false)),
    (
        Action::Subtitles,
        "Toggle subtitles",
        Binding::new(Key::S, false, false),
    ),
    (
        Action::AudioTrack,
        "Cycle audio tracks",
        Binding::new(Key::A, false, false),
    ),
    (
        Action::SubtitleTrack,
        "Cycle subtitle tracks",
        Binding::new(Key::J, false, false),
    ),
    (Action::Open, "Open file", Binding::new(Key::O, true, false)),
    (
        Action::Folder,
        "Open folder",
        Binding::new(Key::O, true, true),
    ),
    (
        Action::Screenshot,
        "Capture screenshot",
        Binding::new(Key::S, true, false),
    ),
    (
        Action::Exit,
        "Exit player",
        Binding::new(Key::Q, true, false),
    ),
    (
        Action::Faster,
        "Increase playback speed",
        Binding::new(Key::Plus, false, false),
    ),
    (
        Action::Slower,
        "Decrease playback speed",
        Binding::new(Key::Minus, false, false),
    ),
    (
        Action::NormalSpeed,
        "Reset playback speed",
        Binding::new(Key::Backspace, false, false),
    ),
];

pub(crate) fn label(action: Action) -> &'static str {
    SHORTCUTS
        .iter()
        .find(|entry| entry.0 == action)
        .map_or("", |entry| entry.1)
}

pub(crate) fn defaults() -> BTreeMap<Action, Binding> {
    SHORTCUTS
        .iter()
        .map(|&(action, _, binding)| (action, binding))
        .collect()
}

pub(crate) fn can_repeat(action: Action) -> bool {
    matches!(
        action,
        Action::Back
            | Action::Forward
            | Action::FarBack
            | Action::FarForward
            | Action::Louder
            | Action::Quieter
            | Action::Faster
            | Action::Slower
    )
}
