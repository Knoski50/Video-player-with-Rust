use crate::{
    app::{App, file_name},
    files::{self, Picker},
    glass,
};
use eframe::egui::{self, ColorImage, Context, Rect, TextureHandle, Ui, pos2, vec2};
use std::{
    collections::VecDeque,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::mpsc::{self, Receiver, TryRecvError},
};

const VIDEO: &[&str] = &[
    "mp4", "m4v", "mkv", "avi", "mov", "webm", "wmv", "asf", "mpg", "mpeg", "m2v", "ts", "mts",
    "m2ts", "vob", "flv", "f4v", "3gp", "3g2", "ogv", "rm", "rmvb", "divx",
];
fn scan(dir: &Path) -> Result<Vec<PathBuf>, String> {
    let mut paths = Vec::new();
    for file in std::fs::read_dir(files::local_path(dir)?)
        .map_err(|e| e.to_string())?
        .flatten()
    {
        let path = file.path();
        if files::extension_matches(&path, VIDEO)
            && file.file_type().is_ok_and(|t| t.is_file())
            && path.to_str().is_some()
        {
            paths.push(path);
        }
    }
    paths.sort_by_cached_key(|p| file_name(p).to_lowercase());
    Ok(paths)
}
fn preview(path: &Path) -> Option<ColorImage> {
    #[cfg(windows)]
    let exe = std::env::current_exe().ok()?.with_file_name("ffmpeg.exe");
    #[cfg(not(windows))]
    let exe = "ffmpeg";
    let mut cmd = Command::new(exe);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    let result = cmd
        .args([
            "-nostdin",
            "-loglevel",
            "error",
            "-protocol_whitelist",
            "file",
            "-threads",
            "1",
            "-filter_threads",
            "1",
            "-ss",
            "0.5",
            "-noaccurate_seek",
            "-i",
        ])
        .arg(path)
        .args([
            "-map",
            "0:v:0",
            "-an",
            "-sn",
            "-frames:v",
            "1",
            "-vf",
            "scale=160:90:force_original_aspect_ratio=decrease,pad=160:90:(ow-iw)/2:(oh-ih)/2",
            "-pix_fmt",
            "rgb24",
            "-threads",
            "1",
            "-f",
            "rawvideo",
            "pipe:1",
        ])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    (result.status.success() && result.stdout.len() == 160 * 90 * 3)
        .then(|| ColorImage::from_rgb([160, 90], &result.stdout))
}
fn background<T: Send + 'static>(
    ctx: &Context,
    work: impl FnOnce() -> T + Send + 'static,
) -> Receiver<T> {
    let ctx = ctx.clone();
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        if tx.send(work()).is_ok() {
            ctx.request_repaint();
        }
    });
    rx
}
pub struct Browser {
    pub library: bool,
    dir: PathBuf,
    scan: Option<Receiver<Result<Vec<PathBuf>, String>>>,
    paths: Vec<PathBuf>,
    error: Option<String>,
    pending: Option<(usize, Receiver<Option<ColorImage>>)>,
    cache: VecDeque<(usize, Option<TextureHandle>)>,
}
impl Browser {
    pub fn new(ctx: &Context, dir: PathBuf) -> Self {
        let path = dir.clone();
        Self {
            library: false,
            dir,
            scan: Some(background(ctx, move || scan(&path))),
            paths: vec![],
            error: None,
            pending: None,
            cache: VecDeque::new(),
        }
    }
    pub fn recent(app: &App) -> Self {
        Self {
            library: true,
            dir: PathBuf::from("Alara recent library"),
            scan: None,
            paths: app.settings.recent.iter().map(|r| r.path.clone()).collect(),
            error: None,
            pending: None,
            cache: VecDeque::new(),
        }
    }
    fn poll(&mut self, ctx: &Context) {
        if let Some(rx) = &self.scan {
            match rx.try_recv() {
                Ok(Ok(files)) => self.paths = files,
                Ok(Err(msg)) => self.error = Some(msg),
                Err(TryRecvError::Disconnected) => self.error = Some("Folder unavailable".into()),
                Err(TryRecvError::Empty) => return,
            }
            self.scan = None;
        }
        if let Some((index, rx)) = &self.pending {
            let image = match rx.try_recv() {
                Ok(v) => v,
                Err(TryRecvError::Empty) => return,
                Err(_) => None,
            };
            self.cache.push_back((
                *index,
                image.map(|pixels| {
                    ctx.load_texture("video preview", pixels, egui::TextureOptions::LINEAR)
                }),
            ));
            if self.cache.len() > 96 {
                self.cache.pop_front();
            }
            self.pending = None;
        }
    }
    fn texture(&mut self, ctx: &Context, index: usize) -> Option<egui::TextureId> {
        if let Some((_, image)) = self.cache.iter().find(|(i, _)| *i == index) {
            return image.as_ref().map(|t| t.id());
        }
        if self.pending.is_none() {
            let path = self.paths[index].clone();
            if !files::extension_matches(&path, VIDEO) || files::local_path(&path).is_err() {
                return None;
            }
            self.pending = Some((index, background(ctx, move || preview(&path))));
        }
        None
    }
}

pub fn draw(app: &mut App, ui: &mut Ui) {
    let browser = app.folder.as_mut().unwrap();
    browser.poll(ui.ctx());
    let mut back = false;
    let mut browse = false;
    ui.horizontal(|ui| {
        back = glass::label_button(ui, "‹ Playlist", false, true).clicked();
        browse = glass::label_button(ui, "Browse elsewhere…", false, true).clicked();
    });
    if back || browse {
        app.folder = None;
        if browse {
            app.open(ui.ctx(), Picker::Add);
        }
        return;
    }
    if browser.scan.is_some() {
        ui.weak("Finding videos…");
        return;
    }
    if let Some(msg) = &browser.error {
        ui.weak(msg);
        return;
    }
    if browser.paths.is_empty() {
        ui.weak(if browser.library {
            "No recent media yet."
        } else {
            "No videos found in this folder."
        });
        return;
    }
    let mut choice = None;
    let mut enqueue = None;
    egui::ScrollArea::vertical()
        .id_salt(&browser.dir)
        .max_height(ui.available_height())
        .show_rows(ui, 58., browser.paths.len(), |ui, range| {
            for index in range {
                let texture = browser.texture(ui.ctx(), index);
                let path = &browser.paths[index];
                let name = file_name(path);
                let (id, row) = ui.allocate_space(vec2(ui.available_width(), 58.));
                let button = Rect::from_min_max(row.min, row.max - vec2(40., 0.));
                let response = glass::button(ui, button, id, &name, true);
                glass::feedback(
                    ui.painter(),
                    &response,
                    button,
                    9,
                    app.current.as_ref() == Some(path),
                );
                let thumb = Rect::from_min_size(row.min + vec2(5., 6.5), vec2(80., 45.));
                ui.painter().rect_filled(thumb, 6, glass::shade(0, 150));
                if let Some(texture) = texture {
                    ui.painter().add(
                        egui::epaint::RectShape::filled(thumb, 6, egui::Color32::WHITE)
                            .with_texture(texture, Rect::from_min_max(pos2(0., 0.), pos2(1., 1.))),
                    );
                } else {
                    glass::glyph(
                        ui.painter(),
                        glass::Glyph::Play,
                        thumb.center(),
                        0.7,
                        glass::MUTED,
                    );
                }
                glass::fitted(
                    ui.painter(),
                    Rect::from_min_max(
                        row.min + vec2(95., 0.),
                        button.max - vec2(4., if browser.library { 18. } else { 0. }),
                    ),
                    &name,
                    13.5,
                    glass::SILVER,
                );
                if browser.library {
                    let seconds = app
                        .settings
                        .recent
                        .iter()
                        .find(|e| e.path == *path)
                        .map_or(0, |e| e.position as u64);
                    let label = if seconds > 0 {
                        format!("Resume  ·  {}:{:02}", seconds / 60, seconds % 60)
                    } else {
                        "Play again".to_owned()
                    };
                    glass::text(
                        ui.painter(),
                        row.min + vec2(95., 40.),
                        egui::Align2::LEFT_CENTER,
                        &label,
                        12.,
                        glass::MUTED,
                    );
                }
                if response.on_hover_text(path.display().to_string()).clicked() {
                    choice = Some(path.clone());
                }
                let queued = app.playlist.contains(path);
                let add =
                    Rect::from_center_size(row.right_center() - vec2(20., 0.), vec2(32., 32.));
                let label = if queued { "Queued" } else { "Add to playlist" };
                let plus = glass::button(ui, add, id.with("queue"), label, !queued);
                glass::feedback(ui.painter(), &plus, add, 12, false);
                let c = add.center();
                if queued {
                    ui.painter().add(egui::Shape::line(
                        vec![c + vec2(-5., 0.), c + vec2(-1., 4.), c + vec2(6., -4.)],
                        egui::Stroke::new(1.6_f32, glass::ACCENT),
                    ));
                } else {
                    for d in [vec2(5., 0.), vec2(0., 5.)] {
                        ui.painter()
                            .line_segment([c - d, c + d], (1.5, glass::SILVER));
                    }
                }
                if !queued && plus.on_hover_text(label).clicked() {
                    enqueue = Some(path.clone());
                }
            }
        });
    if let Some(path) = enqueue {
        app.playlist.push(path);
    }
    if let Some(path) = choice {
        if !app.playlist.contains(&path) {
            app.playlist.push(path.clone());
        }
        app.play(ui.ctx(), path);
        app.folder = None;
        app.show_playlist = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_neighboring_videos() {
        let dir = std::env::temp_dir().join(format!("alara-neighbors-{}", rand::random::<u64>()));
        std::fs::create_dir_all(dir.join("folder.mp4")).unwrap();
        for f in ["B.MKV", "a.mp4", "c.mp3", "d.srt", "folder.mp4/hidden.mp4"] {
            std::fs::write(dir.join(f), []).unwrap();
        }
        assert_eq!(scan(&dir).unwrap(), [dir.join("a.mp4"), dir.join("B.MKV")]);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
