#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(not(target_os = "windows"))]
compile_error!(
    "Multi-Monitor Brightness currently targets Windows. Build for x86_64-pc-windows-msvc."
);

mod app;
#[cfg(feature = "ui-capture")]
mod capture;
mod config;
mod host;
mod i18n;
mod icon;
mod instance;
mod model;
mod monitors;
mod motion;
mod platform;
mod profiles;
mod splash;
#[cfg(feature = "ui-capture")]
mod splash_record;
mod startup;
mod theme;
mod update_panel;
mod updater;

const VERSION: &str = env!("CARGO_PKG_VERSION");

fn main() {
    if let Err(error) = run() {
        #[cfg(feature = "ui-capture")]
        if std::env::var_os("MMB_CAPTURE_TO").is_some()
            || std::env::var_os("MMB_SPLASH_RECORD_TO").is_some()
        {
            eprintln!("{error}");
            std::process::exit(1);
        }
        #[cfg(feature = "updater-smoke-test")]
        if std::env::var_os("MMB_UPDATER_SMOKE").is_some() {
            eprintln!("{error}");
            std::process::exit(1);
        }
        #[cfg(feature = "render-smoke-test")]
        if std::env::var_os("MMB_RENDER_TEST").is_some() {
            eprintln!("{error}");
            std::process::exit(1);
        }
        platform::message(&error);
        std::process::exit(1);
    }
}

fn run() -> Result<(), String> {
    let arguments: Vec<_> = std::env::args_os().skip(1).collect();
    #[cfg(feature = "updater-smoke-test")]
    if updater::smoke_cli(&arguments)? {
        return Ok(());
    }
    if arguments.len() == 1 && arguments[0] == "--apply-update" {
        return updater::apply_update();
    }
    let mut demo = false;
    let mut portable = false;
    let mut start_in_tray = false;
    let mut open_settings = false;
    let mut updated = false;
    let mut cleanup = None;
    let mut arguments = arguments.into_iter();
    while let Some(argument) = arguments.next() {
        let argument = argument.to_string_lossy();
        match argument.as_ref() {
            "--demo" => demo = true,
            "--portable" => portable = true,
            "--startup" => start_in_tray = true,
            "--settings" => open_settings = true,
            "--updated" => updated = true,
            "--cleanup-update" => {
                cleanup = Some(std::path::PathBuf::from(
                    arguments.next().ok_or("Missing update cleanup folder")?,
                ))
            }
            "--help" | "-h" => {
                let language = platform::preferred_language();
                let text = |key: &'static str| language.text(key);
                platform::message(&format!(
                    "Multi-Monitor Brightness {VERSION}\n\n{}\n\n--portable   {}\n--startup    {}\n--settings   {}\n--demo       {}\n\n{}\n{}\n{}",
                    text("Brightness control without leaving the keyboard."),
                    text("Keep settings beside the executable"),
                    text("Start quietly in the system tray"),
                    text("Open preferences instead of the brightness popup"),
                    text("Preview with simulated displays; no hardware changes or saved settings"),
                    text("Default shortcuts: Ctrl + Alt + Up / Down."),
                    text("Open brightness: Ctrl + Alt + B."),
                    text("Quit from the tray menu or the application footer.")
                ));
                return Ok(());
            }
            _ => {
                return Err(format!(
                    "Unknown option: {argument}\n\nUse --help to see available options."
                ));
            }
        }
    }
    #[cfg(feature = "ui-capture")]
    if std::env::var_os("MMB_CAPTURE_TO").is_some() {
        if !demo {
            return Err("Self-capture requires --demo to isolate hardware and preferences.".into());
        }
        if let Ok(tab) = std::env::var("MMB_CAPTURE_TAB")
            && !["popup", "settings", "schedule", "profiles", "splash"].contains(&tab.as_str())
        {
            return Err(format!("Unsupported capture screen: {tab}"));
        }
    }
    #[cfg(feature = "ui-capture")]
    if std::env::var_os("MMB_SPLASH_RECORD_TO").is_some()
        && (!demo
            || start_in_tray
            || std::env::var_os("MMB_CAPTURE_TO").is_some()
            || std::env::var_os("MMB_RENDER_TEST").is_some())
    {
        return Err("Splash recording requires a visible, isolated --demo launch.".into());
    }
    let open = if start_in_tray {
        None
    } else if open_settings {
        Some(instance::Open::Settings)
    } else {
        Some(instance::Open::Brightness)
    };
    let Some(instance) = instance::Instance::acquire(demo, open)
        .map_err(|error| format!("Could not create application lock: {error}"))?
    else {
        if let Some(directory) = cleanup {
            updater::cleanup_after_update(directory);
        }
        return Ok(());
    };
    let open_settings = open_settings && !start_in_tray;
    let preferences_size = platform::preferences_size(1.0);
    let viewport = egui::ViewportBuilder::default()
        .with_title(platform::PREFERENCES_TITLE)
        .with_inner_size(preferences_size)
        .with_visible(open_settings)
        .with_active(std::env::var_os("MMB_CAPTURE_TO").is_none())
        .with_min_inner_size(preferences_size.min(egui::vec2(500.0, 360.0)))
        .with_icon(egui::IconData {
            rgba: icon::rgba(64),
            width: 64,
            height: 64,
        });
    host::run(viewport, move |cc| {
        let activation = instance
            .listen(cc.egui_ctx.clone())
            .map_err(|error| format!("Could not listen for application activation: {error}"))?;
        let app = app::MultiMonitorBrightness::new(
            cc,
            demo,
            portable,
            start_in_tray,
            open_settings,
            updated,
        );
        if let Some(directory) = cleanup {
            updater::cleanup_after_update(directory);
        }
        Ok(Box::new(app::Application::new(app, instance, activation)))
    })?;
    Ok(())
}
