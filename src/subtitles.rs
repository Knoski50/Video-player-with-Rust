use crate::{
    extensions::MODELS,
    files::{SUBTITLES, extension_matches},
};
use eframe::egui;
use std::{
    fs,
    hash::{Hash, Hasher},
    path::{Path, PathBuf},
    sync::mpsc::{self, Receiver},
};

pub fn cache_key(
    file: &Path,
    meta: &fs::Metadata,
    model: &str,
    translate: bool,
    track: usize,
) -> String {
    let mut hash = std::collections::hash_map::DefaultHasher::new();
    (
        file,
        meta.len(),
        meta.modified().ok(),
        model,
        translate,
        track,
    )
        .hash(&mut hash);
    format!("Alara-{:016x}", hash.finish())
}

#[derive(Default)]
pub struct Picker {
    source: Option<(PathBuf, usize)>,
    rx: Option<Receiver<Vec<(String, PathBuf)>>>,
    pub entries: Vec<(String, PathBuf)>,
}
impl Picker {
    pub fn loading(&self) -> bool {
        self.rx.is_some()
    }
    pub fn update(&mut self, ctx: &egui::Context, file: Option<&Path>, tracks: usize) {
        let Some(file) = file.filter(|f| f.is_absolute()) else {
            *self = Self::default();
            return;
        };
        if !self
            .source
            .as_ref()
            .is_some_and(|(f, n)| f == file && *n == tracks)
        {
            let file = file.to_owned();
            self.source = Some((file.clone(), tracks));
            self.entries.clear();
            let (tx, rx) = mpsc::channel();
            self.rx = Some(rx);
            let ctx = ctx.clone();
            std::thread::spawn(move || {
                let _ = tx.send(scan(&file, tracks, &crate::extensions::folder()));
                ctx.request_repaint();
            });
        }
        if let Some(rx) = &self.rx
            && let Ok(entries) = rx.try_recv()
        {
            self.entries = entries;
            self.rx = None;
        }
    }
}

fn scan(file: &Path, tracks: usize, cache: &Path) -> Vec<(String, PathBuf)> {
    let mut entries = Vec::new();
    let Some(parent) = file.parent() else {
        return entries;
    };
    let stem = file
        .file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .to_lowercase();
    let Ok(meta) = file.metadata() else {
        return entries;
    };
    for track in 0..tracks.max(1) {
        for model in MODELS {
            for translate in [false, true] {
                let dir = cache.join(cache_key(file, &meta, model, translate, track));
                let legacy = dir.with_extension("srt");
                let path = if dir.join(".complete").is_file() {
                    let Ok(name) = fs::read_to_string(dir.join(".alara-captions")) else {
                        continue;
                    };
                    if Path::new(&name).file_name() != Some(std::ffi::OsStr::new(&name))
                        || !name.ends_with(".srt")
                    {
                        continue;
                    }
                    dir.join(name)
                } else {
                    legacy
                };
                let path = if path.is_file() {
                    path
                } else {
                    path.with_extension("vtt")
                };
                if path.is_file() {
                    let mode = if translate {
                        "English translation"
                    } else {
                        "Original"
                    };
                    entries.push((
                        format!("Auto CC · {model} · {mode} · Audio {}", track + 1),
                        path,
                    ));
                }
            }
        }
    }
    let mut local = Vec::new();
    let mut other = Vec::new();
    let disc = parent
        .parent()
        .filter(|bdmv| parent.ends_with("STREAM") && bdmv.ends_with("BDMV"))
        .and_then(Path::parent);
    let root = disc.unwrap_or(parent);
    let mut dirs = vec![(parent.to_owned(), 0)];
    if let Some(disc) = disc {
        dirs.push((disc.to_owned(), 0));
    }
    while let Some((dir, depth)) = dirs.pop() {
        let Ok(items) = fs::read_dir(&dir) else {
            continue;
        };
        for item in items.flatten() {
            let path = item.path();
            let Ok(kind) = item.file_type() else { continue };
            let name = item.file_name().to_string_lossy().to_lowercase();
            if kind.is_dir()
                && depth < 4
                && (depth > 0
                    || matches!(
                        name.as_str(),
                        "subs" | "subtitles" | "sub" | "subtitle" | "captions" | "subpics"
                    )
                    || name == stem
                    || name == format!("{stem}.subs")
                    || name == format!("{stem} subs"))
            {
                dirs.push((path, depth + 1));
                continue;
            }
            if !kind.is_file() || !extension_matches(&path, SUBTITLES) {
                continue;
            }
            let base = path
                .file_stem()
                .unwrap_or_default()
                .to_string_lossy()
                .to_lowercase();
            if name.ends_with(".sub") && path.with_extension("idx").is_file() {
                continue;
            }
            let matched = base.strip_prefix(&stem).is_some_and(|rest| {
                rest.is_empty() || rest.starts_with(['.', ' ', '_', '-', '[', '('])
            });
            let label = path
                .strip_prefix(root)
                .unwrap_or(&path)
                .display()
                .to_string();
            if matched {
                local.push((label, path));
            } else if depth > 0 {
                other.push((label, path));
            }
        }
    }
    local.sort();
    other.sort();
    entries.extend(local);
    entries.extend(other);
    entries
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn finds_matching_cache_and_nested_disc_subtitles() {
        let root = std::env::temp_dir().join(format!("alara-picker-{}", rand::random::<u64>()));
        let video = root.join("Film.mkv");
        fs::create_dir_all(root.join("Subs/Film")).unwrap();
        for name in [
            "Film.mkv",
            "Film.en.srt",
            "Film2.srt",
            "Subs/Film/fr.ass",
            "Subs/Film.es.vtt",
            "Subs/English.sup",
            "Subs/German.idx",
            "Subs/German.sub",
        ] {
            fs::write(root.join(name), "").unwrap();
        }
        let cache = root.join("cache");
        let key = cache_key(&video, &video.metadata().unwrap(), "tiny", true, 1);
        let dir = cache.join(key);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join(".alara-captions"), "Film.tiny.srt").unwrap();
        fs::write(dir.join("Film.tiny.srt"), "").unwrap();
        assert_eq!(scan(&video, 2, &cache).len(), 5);
        fs::write(dir.join(".complete"), "").unwrap();
        let found = scan(&video, 2, &cache);
        assert_eq!(found.len(), 6);
        assert!(found[0].0.contains("English translation · Audio 2"));
        assert_eq!(scan(&video, 1, &cache).len(), 5);
        assert!(found.iter().any(|(_, p)| p.ends_with("English.sup")));
        assert!(
            !found
                .iter()
                .any(|(_, p)| p.ends_with("Film2.srt") || p.ends_with("German.sub"))
        );
        let stream = root.join("BDMV/STREAM/00001.m2ts");
        fs::create_dir_all(stream.parent().unwrap()).unwrap();
        fs::write(&stream, "").unwrap();
        assert_eq!(scan(&stream, 1, &cache).len(), 4);
        fs::remove_dir_all(root).unwrap();
    }
}
