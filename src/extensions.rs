use crate::app::App;
use eframe::egui;
use std::{
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::mpsc::{self, Receiver},
    time::Duration,
};

pub const MODELS: [&str; 4] = ["tiny", "base", "small", "medium"];

pub fn root() -> PathBuf {
    std::env::current_exe()
        .expect("running executable")
        .with_file_name("components")
}
pub fn component(name: &str) -> PathBuf {
    match name {
        "engine" => root().join("whisper/whisper-cli.exe"),
        "torrent" => root().join("torrent/python.exe"),
        _ => root().join(format!("ggml-{name}.bin")),
    }
}
fn hidden(path: &Path) -> Command {
    #[allow(unused_mut)]
    let mut cmd = Command::new(path);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    cmd
}
pub fn install(name: &str) -> Result<String, String> {
    if !cfg!(windows) {
        return Err("Component downloads require Windows.".into());
    }
    if !MODELS.contains(&name) && !matches!(name, "engine" | "captions" | "torrent" | "update") {
        return Err("Unknown component".into());
    }
    let shell = PathBuf::from(std::env::var_os("SystemRoot").ok_or("Missing Windows folder")?)
        .join("System32/WindowsPowerShell/v1.0/powershell.exe");
    let result = hidden(&shell)
        .args([
            "-NoLogo",
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            include_str!("../installer/components.ps1"),
        ])
        .env_remove("PSModulePath")
        .env("ALARA_VERSION", env!("CARGO_PKG_VERSION"))
        .env("ALARA_COMPONENT", name)
        .env("ALARA_COMPONENTS", root())
        .output()
        .map_err(|e| e.to_string())?;
    if !result.status.success() {
        return Err(String::from_utf8_lossy(&result.stderr)
            .lines()
            .next()
            .unwrap_or("Download failed. Check connectivity and disk space.")
            .chars()
            .take(190)
            .collect());
    }
    Ok(if name == "update" {
        String::from_utf8_lossy(&result.stdout).trim().to_owned()
    } else {
        format!("Installed {name}.")
    })
}

pub fn setup_request() -> Result<bool, String> {
    let mut args = std::env::args_os().skip(1);
    if args.next().as_deref() != Some(std::ffi::OsStr::new("--install")) {
        return Ok(false);
    }
    let name = args.next().ok_or("Missing component")?;
    install(name.to_str().unwrap_or_default())?;
    Ok(true)
}
#[derive(Default)]
pub struct Extensions {
    pub available: Option<String>,
    pub updating: bool,
    pub picker: crate::subtitles::Picker,
    task: Option<Receiver<Result<Output, String>>>,
    pub status: String,
    pub pending: bool,
    pub confirm_delete: bool,
    cancel: Option<Arc<AtomicBool>>,
    progress: Option<Receiver<PathBuf>>,
    pub attached: Option<PathBuf>,
    pub last: Option<PathBuf>,
}
pub enum Output {
    Restart,
    Checked(String),
    Message(String),
    Captions(PathBuf),
}
impl Extensions {
    pub fn cancel(&mut self) {
        if let Some(stop) = &self.cancel {
            stop.store(true, Ordering::Relaxed);
        }
        self.progress = None;
        self.attached = None;
    }
    pub fn busy(&self) -> bool {
        self.task.is_some()
    }
    pub fn start(
        &mut self,
        ctx: &egui::Context,
        label: &str,
        work: impl FnOnce() -> Result<Output, String> + Send + 'static,
    ) {
        if self.busy() {
            return;
        }
        self.status = label.into();
        let (tx, rx) = mpsc::channel();
        self.task = Some(rx);
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(work());
            ctx.request_repaint();
        });
    }
    pub fn upgrade(&mut self, ctx: &egui::Context) {
        if let Some(tag) = self.available.clone()
            && !self.busy()
        {
            self.updating = true;
            self.start(
                ctx,
                "Downloading and verifying Alara… Keep this window open.",
                move || update_player(tag),
            );
        }
    }
    pub fn download(&mut self, ctx: &egui::Context, name: &'static str) {
        self.start(
            ctx,
            if name == "update" {
                "Checking GitHub…"
            } else {
                "Downloading and verifying files…"
            },
            move || {
                install(name).map(if name == "update" {
                    Output::Checked
                } else {
                    Output::Message
                })
            },
        )
    }
    pub fn remove(&mut self, ctx: &egui::Context, name: &'static str) {
        self.start(ctx, "Removing…", move || {
            let path = component(name);
            if matches!(name, "engine" | "torrent") {
                std::fs::remove_dir_all(path.parent().unwrap())
            } else {
                std::fs::remove_file(path)
            }
            .map_err(|e| e.to_string())?;
            Ok(Output::Message(format!("Removed {name}.")))
        })
    }
}
use std::{
    collections::BTreeMap,
    fs,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};
pub(crate) fn folder() -> PathBuf {
    root().with_file_name("captions")
}
fn track_id(app: &App, path: &Path) -> Option<i64> {
    app.tracks
        .iter()
        .find(|t| t.kind == "sub" && Path::new(&t.filename) == path)
        .map(|t| t.id)
}
pub fn detach(app: &mut App) {
    if let Some(ref path) = app.extensions.attached
        && let Some(id) = track_id(app, path)
    {
        app.command(&["sub-remove", &id.to_string()]);
    }
    app.extensions.cancel();
}
fn attach(app: &mut App, path: PathBuf) {
    if !app.ready() || !app.settings.auto_cc {
        return;
    }
    if let Some(id) = track_id(app, &path) {
        app.command(&["sub-reload", &id.to_string()]);
    } else if app.extensions.attached.as_ref() != Some(&path) {
        app.command(&[
            "sub-add",
            &path.to_string_lossy(),
            "select",
            "Alara Auto CC",
        ]);
        app.set_bool("sub-visibility", true);
    }
    app.extensions.attached = Some(path);
}
pub fn toggle_auto(app: &mut App, ctx: &egui::Context) {
    app.settings.auto_cc = !app.settings.auto_cc;
    app.changed(ctx);
    if app.settings.auto_cc {
        app.extensions.pending = true;
        schedule(app, ctx);
    } else {
        app.extensions.pending = false;
        detach(app);
        app.extensions.status = "Auto CC off".into();
        app.notice(ctx, "Auto CC off".into());
    }
}
pub fn schedule(app: &mut App, ctx: &egui::Context) {
    if !app.extensions.pending || !app.settings.auto_cc || app.extensions.busy() || !app.ready() {
        return;
    }
    let Some(file) = app.current.clone().filter(|p| p.is_absolute()) else {
        app.extensions.pending = false;
        return;
    };
    let Some(track) = app
        .tracks
        .iter()
        .filter(|t| t.kind == "audio" && !t.external)
        .position(|t| t.selected)
    else {
        return;
    };
    let model = MODELS[app.settings.caption_model.min(3)];
    if !component("engine").is_file() || !component(model).is_file() {
        app.extensions.pending = false;
        app.extensions.status =
            format!("Auto CC needs Whisper and {model}. Install them in Extensions.");
        app.notice(ctx, app.extensions.status.clone());
        return;
    }
    app.extensions.pending = false;
    let job = Job {
        file,
        model,
        translate: app.settings.translate_cc,
        track,
        position: app.position,
        duration: app.duration,
    };
    let stop = Arc::new(AtomicBool::new(false));
    let (tx, rx) = mpsc::channel();
    app.extensions.cancel = Some(stop.clone());
    app.extensions.progress = Some(rx);
    let repaint = ctx.clone();
    app.extensions
        .start(ctx, "Auto CC · transcribing locally…", move || {
            job.generate(&stop, |path| {
                let _ = tx.send(path);
                repaint.request_repaint();
            })
        });
    app.notice(ctx, format!("Auto CC · {model}"));
}
pub fn poll(app: &mut App, ctx: &egui::Context) {
    if let Some(path) = app
        .extensions
        .progress
        .as_ref()
        .and_then(|rx| rx.try_iter().last())
    {
        attach(app, path);
    }
    let Some(rx) = &app.extensions.task else {
        return;
    };
    let result = match rx.try_recv() {
        Ok(r) => r,
        Err(mpsc::TryRecvError::Empty) => return,
        Err(_) => Err("Component worker stopped.".into()),
    };
    app.extensions.task = None;
    app.extensions.progress = None;
    if app
        .extensions
        .cancel
        .take()
        .is_some_and(|flag| flag.load(Ordering::Relaxed))
    {
        return;
    }
    app.extensions.updating = false;
    let note = match result {
        Ok(Output::Checked(version)) => {
            app.extensions.available = version.starts_with('v').then(|| version.clone());
            if app.extensions.available.is_some() {
                format!("Alara {version} available · Settings → Extensions")
            } else {
                version
            }
        }
        Ok(Output::Restart) => {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            "Verified · restarting Alara…".into()
        }

        Ok(Output::Captions(srt)) => {
            app.extensions.last = Some(srt.clone());
            if app.extensions.attached.as_ref() != Some(&srt) {
                attach(app, srt);
            }
            "Captions ready · SRT and VTT saved".to_owned()
        }
        Ok(Output::Message(msg)) => {
            if let Some(name) = msg
                .strip_prefix("Installed ")
                .and_then(|s| s.strip_suffix('.'))
            {
                if let Some(index) = MODELS
                    .iter()
                    .position(|&m| m == if name == "captions" { "base" } else { name })
                {
                    app.settings.caption_model = index;
                    app.changed(ctx);
                    if app.settings.auto_cc {
                        detach(app);
                    }
                }
                app.extensions.pending = app.settings.auto_cc;
            }
            msg
        }
        Err(msg) => format!("Extensions · {msg}"),
    };
    app.extensions.status = note.clone();
    if !note.contains("up to date") {
        app.notice(ctx, note);
    }
}

fn run(command: &mut Command, step: &str, stop: &AtomicBool) -> Result<(), String> {
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| e.to_string())?;
    loop {
        if stop.load(Ordering::Relaxed) {
            let _ = child.kill();
            let _ = child.wait();
            return Err("Cancelled".into());
        }
        if let Some(status) = child.try_wait().map_err(|e| e.to_string())? {
            return if status.success() {
                Ok(())
            } else {
                Err(format!(
                    "{step} failed. Check the media, model and free space."
                ))
            };
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}
fn shifted(stamp: &str, offset: u64, sep: char) -> Option<String> {
    let (h, rest) = stamp.trim().split_once(':')?;
    let (m, rest) = rest.split_once(':')?;
    let (sec, ms) = rest.split_once(',')?;
    let seconds = offset
        + sec.parse::<u64>().ok()?
        + h.parse::<u64>().ok()? * 3600
        + m.parse::<u64>().ok()? * 60;
    Some(format!(
        "{:02}:{:02}:{:02}{sep}{ms}",
        seconds / 3600,
        (seconds / 60) % 60,
        seconds % 60
    ))
}
fn render(parts: &BTreeMap<u64, String>, vtt: bool) -> String {
    let mut out = if vtt {
        "WEBVTT\n\n".to_owned()
    } else {
        String::new()
    };
    let sep = if vtt { '.' } else { ',' };
    let mut n = 0;
    for (&offset, text) in parts {
        for cue in text.split("\n\n") {
            let mut lines = cue.lines();
            let Some((a, b)) = lines.find_map(|l| l.split_once(" --> ")) else {
                continue;
            };
            let (Some(a), Some(b)) = (shifted(a, offset, sep), shifted(b, offset, sep)) else {
                continue;
            };
            n += 1;
            if !vtt {
                out.push_str(&format!("{n}\n"));
            }
            out.push_str(&format!(
                "{a} --> {b}\n{}\n\n",
                lines.collect::<Vec<_>>().join("\n")
            ));
        }
    }
    out
}
struct Job {
    file: PathBuf,
    model: &'static str,
    translate: bool,
    track: usize,
    position: f64,
    duration: f64,
}
impl Job {
    fn generate(&self, stop: &AtomicBool, progress: impl Fn(PathBuf)) -> Result<Output, String> {
        let file = &self.file;
        let meta = file.metadata().map_err(|e| e.to_string())?;
        let dir = folder().join(crate::subtitles::cache_key(
            file,
            &meta,
            self.model,
            self.translate,
            self.track,
        ));
        fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let stem = file
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .chars()
            .take(140)
            .collect::<String>();
        let base = dir.join(format!("{stem}.{}.srt", self.model));
        let marker = dir.join(".alara-captions");
        let done = dir.join(".complete");
        if base.is_file() && base.with_extension("vtt").is_file() && done.exists() {
            return Ok(Output::Captions(base));
        }
        fs::write(
            &marker,
            base.file_name().unwrap().to_string_lossy().as_bytes(),
        )
        .map_err(|e| e.to_string())?;
        if done.exists() {
            fs::remove_file(&done).map_err(|e| e.to_string())?;
        }
        let temp = dir.join(format!("pending-{}", rand::random::<u64>()));
        let wav = temp.with_extension("wav");
        let result = (|| {
            let mut parts = BTreeMap::new();
            let mut spans = vec![];
            if self.duration > 40. {
                let end = self.duration.ceil() as u64;
                let start = (self.position as u64)
                    .saturating_sub(2)
                    .min(end.saturating_sub(1));
                let next = (start + 30).min(end);
                spans.push((start, next - start));
                for (mut a, b) in [(next, end), (0, start)] {
                    while a < b {
                        let len = (b - a).min(120);
                        spans.push((a, len));
                        a += len;
                    }
                }
            } else {
                spans.push((0, 0));
            }
            for (offset, len) in spans {
                if stop.load(Ordering::Relaxed) {
                    return Err("Cancelled".into());
                }
                let mut decode = hidden(&root().with_file_name("ffmpeg.exe"));
                decode.args([
                    "-nostdin",
                    "-y",
                    "-loglevel",
                    "error",
                    "-protocol_whitelist",
                    "file",
                ]);
                if len > 0 {
                    decode.args(["-ss", &offset.to_string(), "-t", &len.to_string()]);
                }
                decode
                    .arg("-i")
                    .arg(file)
                    .args([
                        "-map",
                        &format!("0:a:{}", self.track),
                        "-vn",
                        "-ar",
                        "16000",
                        "-ac",
                        "1",
                        "-c:a",
                        "pcm_s16le",
                    ])
                    .arg(&wav);
                run(&mut decode, "Audio extraction", stop)?;
                if wav.metadata().is_ok_and(|m| m.len() < 3200) {
                    continue;
                }
                let mut transcribe = hidden(&component("engine"));
                transcribe
                    .arg("-m")
                    .arg(component(self.model))
                    .arg("-f")
                    .arg(&wav)
                    .args(["-l", "auto", "-t", "4", "-osrt", "-of"])
                    .arg(&temp);
                if self.translate {
                    transcribe.arg("-tr");
                }
                run(&mut transcribe, "Transcription", stop)?;
                let text = fs::read_to_string(temp.with_extension("srt"))
                    .map_err(|e| e.to_string())?
                    .replace("\r\n", "\n");
                if !text.contains(" --> ") {
                    continue;
                }
                parts.insert(offset, text);
                for (ext, vtt) in [("vtt", true), ("srt", false)] {
                    let pending = temp.with_extension("part");
                    fs::write(&pending, render(&parts, vtt))
                        .and_then(|_| fs::rename(&pending, base.with_extension(ext)))
                        .map_err(|e| e.to_string())?;
                }
                progress(base.clone());
            }
            if parts.is_empty() {
                return Err("No speech detected.".into());
            }
            fs::write(done, b"").map_err(|e| e.to_string())?;
            Ok(Output::Captions(base))
        })();
        for ext in ["wav", "srt", "part"] {
            let _ = fs::remove_file(temp.with_extension(ext));
        }
        result
    }
}
pub fn delete(app: &mut App, ctx: &egui::Context) {
    app.settings.auto_cc = false;
    app.extensions.pending = false;
    detach(app);
    app.extensions.last = None;
    app.changed(ctx);
    app.extensions
        .start(ctx, "Deleting generated subtitles…", || {
            clean(&folder())
                .map(|n| Output::Message(format!("Deleted {n} generated subtitle files.")))
                .map_err(|e| e.to_string())
        });
}
fn clean(root: &Path) -> std::io::Result<usize> {
    if !root.exists() {
        return Ok(0);
    }
    if !fs::symlink_metadata(root)?.is_dir() {
        return Err(std::io::Error::other("Unexpected caption folder"));
    }
    let mut count = 0;
    for item in fs::read_dir(root)? {
        let item = item?;
        let path = item.path();
        let is_cache = |s: &str| {
            s.strip_prefix("Alara-")
                .is_some_and(|k| k.len() == 16 && k.bytes().all(|b| b.is_ascii_hexdigit()))
        };
        let kind = item.file_type()?;
        if kind.is_dir() && is_cache(&item.file_name().to_string_lossy()) {
            let manifest = path.join(".alara-captions");
            let Ok(name) = fs::read_to_string(&manifest) else {
                continue;
            };
            if Path::new(&name).file_name() != Some(std::ffi::OsStr::new(&name))
                || !MODELS.iter().any(|m| name.ends_with(&format!(".{m}.srt")))
            {
                continue;
            }
            for ext in ["srt", "vtt"] {
                let p = path.join(&name).with_extension(ext);
                if p.is_file() {
                    fs::remove_file(p)?;
                    count += 1;
                }
            }
            let _ = fs::remove_file(path.join(".complete"));
            fs::remove_file(manifest)?;
            let _ = fs::remove_dir(path);
        } else if kind.is_file()
            && path.extension().is_some_and(|s| s == "srt")
            && is_cache(&path.file_stem().unwrap().to_string_lossy())
            && path.with_extension("vtt").is_file()
        {
            fs::remove_file(path.with_extension("vtt"))?;
            fs::remove_file(path)?;
            count += 2;
        }
    }
    Ok(count)
}

fn update_player(tag: String) -> Result<Output, String> {
    use std::io::{BufRead, BufReader};
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    if !exe
        .file_name()
        .is_some_and(|n| n.eq_ignore_ascii_case("alara.exe"))
    {
        return Err("Restore the filename alara.exe before updating.".into());
    }
    let shell = PathBuf::from(std::env::var_os("SystemRoot").ok_or("Missing Windows folder")?)
        .join("System32/WindowsPowerShell/v1.0/powershell.exe");
    let mut helper = hidden(&shell)
        .args([
            "-NoLogo",
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            concat!(
                include_str!("../installer/update.ps1"),
                "\ntry {Update-Alara} catch {[Console]::WriteLine($_.Exception.Message);exit 1}"
            ),
        ])
        .env_remove("PSModulePath")
        .env("ALARA_PID", std::process::id().to_string())
        .env("ALARA_HOME", exe.parent().unwrap())
        .env("ALARA_VERSION", env!("CARGO_PKG_VERSION"))
        .env("ALARA_TARGET", tag)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| e.to_string())?;
    let mut reader = BufReader::new(helper.stdout.take().unwrap());
    let mut line = String::new();
    reader.read_line(&mut line).map_err(|e| e.to_string())?;
    if line.trim() == "READY" {
        std::thread::spawn(move || {
            let _ = helper.wait();
        });
        Ok(Output::Restart)
    } else {
        let _ = helper.wait();
        Err(if line.trim().is_empty() {
            "Updater could not start. Check Windows PowerShell.".into()
        } else {
            line.trim().into()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn captions_sort_and_carry_across_hours() {
        let cue = "1\n00:00:02,100 --> 00:00:04,500\nSpeech\nsecond line\n\n";
        let parts = BTreeMap::from([(3597, cue.into()), (0, cue.into())]);
        assert!(
            render(&parts, false).contains("2\n00:59:59,100 --> 01:00:01,500\nSpeech\nsecond line")
        );
        assert!(render(&parts, true).starts_with("WEBVTT\n\n00:00:02.100 --> 00:00:04.500"));
    }
    #[test]
    fn cleanup_preserves_unrelated_subtitles() {
        let root = std::env::temp_dir().join(format!("alara-test-{}", rand::random::<u64>()));
        let dir = root.join("Alara-0123456789abcdef");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join(".alara-captions"), "Film.1.tiny.srt").unwrap();
        for file in ["Film.1.tiny.srt", "Film.1.tiny.vtt", "Manual.srt"] {
            fs::write(dir.join(file), "cue").unwrap();
        }
        for file in [
            "Alara-1111111111111111.srt",
            "Alara-1111111111111111.vtt",
            "Manual.vtt",
        ] {
            fs::write(root.join(file), "cue").unwrap();
        }
        assert_eq!(clean(&root).unwrap(), 4);
        assert!(root.join("Manual.vtt").exists() && dir.join("Manual.srt").exists());
        assert_eq!(clean(&root).unwrap(), 0);
        fs::remove_dir_all(root).unwrap();
    }
}
