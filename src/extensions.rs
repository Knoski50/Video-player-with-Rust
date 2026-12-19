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
    task: Option<Receiver<Result<Output, String>>>,
    pub status: String,
    pub translate: bool,
    pub last: Option<PathBuf>,
}
pub enum Output {
    Message(String),
    Captions(PathBuf, PathBuf),
}
impl Extensions {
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
    pub fn download(&mut self, ctx: &egui::Context, name: &'static str) {
        self.start(
            ctx,
            if name == "update" {
                "Checking GitHub…"
            } else {
                "Downloading and verifying files…"
            },
            move || install(name).map(Output::Message),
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
pub fn poll(app: &mut App, ctx: &egui::Context) {
    let Some(rx) = &app.extensions.task else {
        return;
    };
    let result = match rx.try_recv() {
        Ok(r) => r,
        Err(mpsc::TryRecvError::Empty) => return,
        Err(_) => Err("Component worker stopped.".into()),
    };
    app.extensions.task = None;
    let note = match result {
        Ok(Output::Captions(file, srt)) => {
            app.extensions.last = Some(srt.clone());
            if app.ready() && app.current.as_ref() == Some(&file) {
                app.command(&["sub-add", &srt.to_string_lossy(), "select"]);
                app.set_bool("sub-visibility", true);
            }
            "Captions ready · SRT and VTT saved".to_owned()
        }
        Ok(Output::Message(msg)) => msg,
        Err(msg) => format!("Extensions · {msg}"),
    };
    app.extensions.status = note.clone();
    if !note.contains("up to date") {
        app.notification = Some((note, std::time::Instant::now() + Duration::from_secs(5)));
        ctx.request_repaint_after(Duration::from_secs(5));
    }
}

fn run(command: &mut Command, step: &str) -> Result<(), String> {
    let status = command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map_err(|e| format!("{step} · {e}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!(
            "{step} failed. Check the media, model and free space."
        ))
    }
}
pub fn captions(
    file: PathBuf,
    model: &str,
    translate: bool,
    track: usize,
) -> Result<Output, String> {
    use std::hash::{Hash, Hasher};
    let meta = file.metadata().map_err(|e| e.to_string())?;
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    (
        &file,
        meta.len(),
        meta.modified().ok(),
        model,
        translate,
        track,
    )
        .hash(&mut hasher);
    let dir = root().with_file_name("captions");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let base = dir.join(format!("Alara-{:016x}", hasher.finish()));
    let srt = base.with_extension("srt");
    if !srt.exists() || !base.with_extension("vtt").exists() {
        let temp = dir.join(format!("pending-{}", rand::random::<u64>()));
        let wav = temp.with_extension("wav");
        let result: Result<(), String> = (|| {
            let mut decode = hidden(&root().with_file_name("ffmpeg.exe"));
            decode
                .args([
                    "-nostdin",
                    "-n",
                    "-loglevel",
                    "error",
                    "-protocol_whitelist",
                    "file",
                    "-i",
                ])
                .arg(&file)
                .args([
                    "-map",
                    &format!("0:a:{track}"),
                    "-vn",
                    "-ar",
                    "16000",
                    "-ac",
                    "1",
                    "-c:a",
                    "pcm_s16le",
                ])
                .arg(&wav);
            run(&mut decode, "Audio extraction")?;
            let mut transcribe = hidden(&component("engine"));
            transcribe
                .arg("-m")
                .arg(component(model))
                .arg("-f")
                .arg(&wav)
                .args(["-l", "auto", "-t", "4", "-osrt", "-ovtt", "-of"])
                .arg(&temp);
            if translate {
                transcribe.arg("-tr");
            }
            run(&mut transcribe, "Transcription")?;
            if temp
                .with_extension("srt")
                .metadata()
                .map_or(true, |m| m.len() == 0)
            {
                return Err("No speech detected.".into());
            }
            for ext in ["srt", "vtt"] {
                std::fs::rename(temp.with_extension(ext), base.with_extension(ext))
                    .map_err(|e| e.to_string())?;
            }
            Ok(())
        })();
        for ext in ["wav", "vtt", "srt"] {
            let _ = std::fs::remove_file(temp.with_extension(ext));
        }
        result?;
    }
    Ok(Output::Captions(file, srt))
}
