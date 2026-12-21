#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod app;
mod brand;
#[cfg(windows)]
mod desktop;
mod effects;
#[cfg(any(windows, test))]
mod explorer;
mod extensions;
mod files;
mod folder;
mod glass;
mod hotkeys;
mod mpv;
mod preferences;
#[cfg(any(windows, test))]
mod scene;
#[cfg(windows)]
mod splash;
mod startup;
mod subtitles;
mod ui;
mod video;
mod window;

use eframe::egui;
use std::path::PathBuf;

fn main() -> std::process::ExitCode {
    match run() {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("Alara: {error}");
            #[cfg(windows)]
            if std::env::var_os("GITHUB_ACTIONS").is_none() {
                rfd::MessageDialog::new()
                    .set_title(brand::NAME)
                    .set_description(error.to_string())
                    .set_level(rfd::MessageLevel::Error)
                    .show();
            }
            std::process::ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    #[cfg(windows)]
    if let Some(arg) = std::env::args_os().nth(1)
        && (arg == "--explorer-enable" || arg == "--explorer-disable")
    {
        desktop::explorer(arg == "--explorer-enable")?;
        return Ok(());
    }
    if extensions::setup_request()? {
        return Ok(());
    }
    #[cfg(windows)]
    if desktop::forward_media() {
        return Ok(());
    }
    let executable = std::env::current_exe()?;
    let override_path = std::env::var_os("ALARA_SETTINGS")
        .or_else(|| std::env::var_os("STILL_SETTINGS"))
        .map(PathBuf::from);
    let settings_path = override_path
        .clone()
        .unwrap_or_else(|| executable.with_file_name("alara.json"));
    let legacy_path = executable.with_file_name("still-player.json");
    let load_path = if override_path.is_none() && !settings_path.exists() && legacy_path.is_file() {
        &legacy_path
    } else {
        &settings_path
    };
    let (settings, issue) = preferences::Preferences::load(load_path);
    let launch = startup::Launch::begin(&settings)?;
    let paths = std::env::args_os()
        .skip(1)
        .filter(|arg| arg != "--enqueue")
        .map(PathBuf::from)
        .collect();
    let mut viewport = egui::ViewportBuilder::default()
        .with_decorations(false)
        .with_app_id(brand::NAME)
        .with_icon(brand::Brand::icon()?)
        .with_inner_size(settings.size)
        .with_min_inner_size([560.0, 360.0])
        .with_drag_and_drop(true);
    if let Some(position) = settings.position {
        viewport = viewport
            .with_position(position)
            .with_clamp_size_to_monitor_size(true);
    }
    let options = eframe::NativeOptions {
        viewport,
        centered: cfg!(windows) && settings.position.is_none() && settings.startup_animation,
        renderer: eframe::Renderer::Glow,
        vsync: true,
        persist_window: false,
        ..Default::default()
    };
    eframe::run_native(
        brand::NAME,
        options,
        Box::new(move |context| {
            Ok(Box::new(startup::Startup::new(
                context,
                settings,
                settings_path,
                issue,
                paths,
                launch,
            )?))
        }),
    )?;
    Ok(())
}
