use std::{
    fs,
    path::{Path, PathBuf},
    sync::mpsc::{self, Receiver},
};

pub(crate) const MEDIA: &[&str] = &[
    "mp4", "m4v", "mkv", "avi", "mov", "webm", "wmv", "asf", "mpg", "mpeg", "m2v", "ts", "mts",
    "m2ts", "vob", "flv", "f4v", "3gp", "3g2", "ogv", "mp3", "aac", "m4a", "wav", "flac", "ogg",
    "oga", "opus", "wma", "aiff", "aif", "ac3", "eac3", "dts", "alac", "amr", "ape", "mka", "m4b",
    "mp2", "wv", "au", "rm", "rmvb", "divx",
];
pub(crate) const SUBTITLES: &[&str] = &["srt", "ass", "ssa", "vtt", "sub", "idx", "sup"];

#[derive(Clone, Copy)]
pub(crate) enum Picker {
    Open,
    Add,
    Folder,
    Subtitle,
    Audio,
}

pub(crate) fn extension_matches(path: &Path, extensions: &[&str]) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| {
            extensions
                .iter()
                .any(|candidate| ext.eq_ignore_ascii_case(candidate))
        })
}

pub(crate) fn local_path(path: &Path) -> Result<PathBuf, String> {
    // Check Windows namespace prefixes before any filesystem access.
    #[cfg(windows)]
    if matches!(path.components().next(), Some(std::path::Component::Prefix(prefix))
        if !matches!(prefix.kind(), std::path::Prefix::Disk(_) | std::path::Prefix::VerbatimDisk(_)))
    {
        return Err("Network and device paths are unavailable".into());
    }
    std::path::absolute(path).map_err(|err| err.to_string())
}

pub(crate) fn local_file(path: &Path) -> Result<PathBuf, String> {
    let path = local_path(path)?;
    if !path.is_file() {
        return Err(format!("File is unavailable: {}", path.display()));
    }
    if path.to_str().is_none() {
        return Err(format!("File path is not UTF-8: {}", path.display()));
    }
    Ok(path)
}

pub(crate) fn collect(paths: Vec<PathBuf>) -> Result<Vec<PathBuf>, String> {
    let mut output = Vec::new();
    for path in paths {
        let path = local_path(&path)?;
        if path.is_dir() {
            let entries =
                fs::read_dir(&path).map_err(|err| format!("{}: {err}", path.display()))?;
            let mut children: Vec<_> = entries
                .filter_map(Result::ok)
                .map(|entry| entry.path())
                .filter(|child| extension_matches(child, MEDIA))
                .filter_map(|child| local_file(&child).ok())
                .collect();
            children.sort_by_cached_key(|child| {
                child
                    .file_name()
                    .map(|name| name.to_string_lossy().to_lowercase())
            });
            output.extend(children);
        } else {
            if extension_matches(&path, &["m3u", "m3u8"]) {
                let path = local_file(&path)?;
                if fs::metadata(&path).map_err(|e| e.to_string())?.len() > 4 * 1024 * 1024 {
                    return Err("Playlist exceeds 4 MiB".into());
                }
                let list = fs::read_to_string(&path).map_err(|e| e.to_string())?;
                for line in list
                    .trim_start_matches(char::from_u32(0xfeff).unwrap())
                    .lines()
                {
                    let entry = line.trim();
                    if entry.is_empty() || entry.starts_with('#') {
                        continue;
                    }
                    if entry.contains("://")
                        || entry.starts_with("//")
                        || entry.starts_with(r"\")
                        || !extension_matches(Path::new(entry), MEDIA)
                    {
                        return Err("Only local media entries are supported in playlists".into());
                    }
                    let item = path.parent().unwrap().join(entry);
                    output.push(local_file(&item)?);
                }
            } else {
                output.push(local_file(&path)?);
            }
        }
    }
    if output.is_empty() {
        return Err("No media files were found".into());
    }
    Ok(output)
}

pub(crate) type FilesResult = (Picker, Result<Vec<PathBuf>, String>);

pub(crate) fn background(
    context: &eframe::egui::Context,
    kind: Picker,
    paths: Option<Vec<PathBuf>>,
) -> Receiver<FilesResult> {
    let (send, receive) = mpsc::channel();
    let context = context.clone();
    std::thread::spawn(move || {
        let result = paths.map_or_else(|| dialog(kind), Ok).and_then(|paths| {
            if paths.is_empty() {
                Ok(paths)
            } else if matches!(kind, Picker::Subtitle | Picker::Audio) {
                paths.iter().map(|path| local_file(path)).collect()
            } else {
                collect(paths)
            }
        });
        let _ = send.send((kind, result));
        context.request_repaint();
    });
    receive
}

#[cfg(windows)]
fn dialog(kind: Picker) -> Result<Vec<PathBuf>, String> {
    let dialog = rfd::FileDialog::new();
    Ok(match kind {
        Picker::Folder => dialog
            .set_title("Open folder")
            .pick_folder()
            .into_iter()
            .collect(),
        Picker::Audio => dialog
            .set_title("Add audio track")
            .pick_file()
            .into_iter()
            .collect(),
        Picker::Subtitle => dialog
            .set_title("Add subtitle")
            .add_filter("Subtitles", SUBTITLES)
            .add_filter("All files", &["*"])
            .pick_file()
            .into_iter()
            .collect(),
        Picker::Open | Picker::Add => dialog
            .set_title("Choose media")
            .add_filter("Media and playlists", &[MEDIA, &["m3u", "m3u8"]].concat())
            .add_filter("All files", &["*"])
            .pick_files()
            .unwrap_or_default(),
    })
}

#[cfg(not(windows))]
fn dialog(kind: Picker) -> Result<Vec<PathBuf>, String> {
    let mut command = std::process::Command::new("zenity");
    command.arg("--file-selection");
    match kind {
        Picker::Folder => {
            command.args(["--directory", "--title=Open folder"]);
        }
        Picker::Subtitle => {
            command.arg("--title=Add subtitle");
        }
        _ => {
            command.args(["--multiple", "--separator=\n", "--title=Choose media"]);
        }
    }
    let output = command
        .output()
        .map_err(|err| format!("Cannot open the file picker (zenity): {err}"))?;
    match output.status.code() {
        Some(0) => Ok(String::from_utf8_lossy(&output.stdout)
            .lines()
            .map(PathBuf::from)
            .collect()),
        Some(1) => Ok(Vec::new()),
        _ => Err(format!("The file picker exited with {}", output.status)),
    }
}
