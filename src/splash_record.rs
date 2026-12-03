//! Opt-in recording of the runtime splash at the CPU renderer's presentation times.
use egui::ViewportId;
use std::{
    fs::{self, File},
    io::BufWriter,
    path::PathBuf,
    time::{Duration, Instant},
};

const TAIL: Duration = Duration::from_millis(550);
const LIMIT: Duration = Duration::from_secs(8);
const TRAY_WARMUP: Duration = Duration::from_millis(800);
const MAX_FRAMES: usize = 160;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Route {
    Launch,
    Forwarded,
    TrayIcon,
    TrayMenu,
    TraySettings,
}

impl Route {
    fn from_environment() -> Result<Self, String> {
        match std::env::var("MMB_SPLASH_RECORD_ROUTE").as_deref() {
            Err(std::env::VarError::NotPresent) | Ok("launch") => Ok(Self::Launch),
            Ok("ipc") => Ok(Self::Forwarded),
            Ok("tray-icon") => Ok(Self::TrayIcon),
            Ok("tray-menu") => Ok(Self::TrayMenu),
            Ok("tray-settings") => Ok(Self::TraySettings),
            _ => Err("Invalid MMB_SPLASH_RECORD_ROUTE".into()),
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Launch => "launch",
            Self::Forwarded => "IPC activation",
            Self::TrayIcon => "native tray icon callback (left-button release)",
            Self::TrayMenu => "native tray menu callback (Brightness)",
            Self::TraySettings => "native tray menu callback (Settings)",
        }
    }

    fn is_tray(self) -> bool {
        matches!(self, Self::TrayIcon | Self::TrayMenu | Self::TraySettings)
    }
}

pub fn validate(demo: bool, start_in_tray: bool) -> Result<(), String> {
    if std::env::var_os("MMB_SPLASH_RECORD_TO").is_none() {
        return Ok(());
    }
    let route = Route::from_environment()?;
    if !demo
        || start_in_tray != (route != Route::Launch)
        || std::env::var_os("MMB_CAPTURE_TO").is_some()
        || std::env::var_os("MMB_RENDER_TEST").is_some()
    {
        return Err(
            "Splash recording requires --demo and --startup only for a tray or IPC route.".into(),
        );
    }
    Ok(())
}

struct Frame {
    captured: Instant,
    size: [u32; 2],
    focused: bool,
    pixels: Vec<u32>,
}

pub struct Recorder {
    directory: PathBuf,
    started: Instant,
    viewport: Option<ViewportId>,
    route: Route,
    request: Option<Instant>,
    controls: Option<Instant>,
    scene_frames: usize,
    timing_only: bool,
    frames: Vec<Frame>,
}

impl Recorder {
    pub fn from_environment() -> Result<Option<Self>, String> {
        let Some(directory) = std::env::var_os("MMB_SPLASH_RECORD_TO") else {
            return Ok(None);
        };
        Ok(Some(Self {
            directory: directory.into(),
            started: Instant::now(),
            viewport: None,
            route: Route::from_environment()?,
            request: None,
            controls: None,
            scene_frames: 0,
            timing_only: std::env::var_os("MMB_SPLASH_RECORD_TIMING_ONLY").is_some(),
            frames: Vec::new(),
        }))
    }

    pub fn tray_event(&mut self, now: Instant) -> Option<Route> {
        if self.route.is_tray() && self.request.is_none() && now >= self.started + TRAY_WARMUP {
            self.request = Some(now);
            return Some(self.route);
        }
        None
    }

    pub fn presented(
        &mut self,
        id: ViewportId,
        splash: bool,
        size: [u32; 2],
        focused: bool,
        pixels: &[u32],
    ) -> Result<(), String> {
        if *self.viewport.get_or_insert(id) != id {
            return Ok(());
        }
        let now = Instant::now();
        if self.route.is_tray() && self.request.is_none() {
            return Err("The application painted a window before the tray action.".into());
        }
        if splash {
            self.scene_frames += 1;
        } else {
            self.controls.get_or_insert(now);
        }
        if self.frames.len() == MAX_FRAMES {
            return Err("The splash recording exceeded its frame limit.".into());
        }
        self.frames.push(Frame {
            captured: now,
            size,
            focused,
            pixels: if self.timing_only {
                Vec::new()
            } else {
                pixels.to_vec()
            },
        });
        Ok(())
    }

    pub fn deadline(&self) -> Instant {
        if self.route.is_tray() && self.request.is_none() {
            self.started + TRAY_WARMUP
        } else {
            self.finish_at()
        }
    }

    pub fn finish_at(&self) -> Instant {
        self.controls
            .map_or(self.started + LIMIT, |controls| controls + TAIL)
    }

    pub fn write(self) -> Result<(), String> {
        let controls = self
            .controls
            .ok_or("The splash did not reach the application.")?;
        let first = self.frames[0].captured;
        fs::create_dir(&self.directory).map_err(|error| error.to_string())?;
        let mut frames = Vec::new();
        for (index, frame) in self.frames.into_iter().enumerate() {
            let name = format!("frame-{index:03}.png");
            if !self.timing_only {
                let file =
                    File::create(self.directory.join(&name)).map_err(|error| error.to_string())?;
                let mut encoder =
                    png::Encoder::new(BufWriter::new(file), frame.size[0], frame.size[1]);
                encoder.set_color(png::ColorType::Rgb);
                encoder.set_compression(png::Compression::Fastest);
                let mut writer = encoder.write_header().map_err(|error| error.to_string())?;
                let rgb: Vec<_> = frame
                    .pixels
                    .iter()
                    .flat_map(|pixel| [(pixel >> 16) as u8, (pixel >> 8) as u8, *pixel as u8])
                    .collect();
                writer
                    .write_image_data(&rgb)
                    .map_err(|error| error.to_string())?;
                writer.finish().map_err(|error| error.to_string())?;
            }
            frames.push(serde_json::json!({
                "file": (!self.timing_only).then_some(name),
                "time_seconds": frame.captured.duration_since(first).as_secs_f64(),
                "size": frame.size,
                "focused": frame.focused,
            }));
        }
        let report = serde_json::json!({
            "version": crate::VERSION,
            "renderer": "CPU / Windows GDI",
            "source": "simulated monitors in an isolated demo session",
            "route": self.route.label(),
            "scene_frames": self.scene_frames,
            "request_to_first_visible_seconds": self.request.map(|at| first.duration_since(at).as_secs_f64()),
            "first_visible_seconds": first.duration_since(self.started).as_secs_f64(),
            "controls_seconds": controls.duration_since(first).as_secs_f64(),
            "end_seconds": (controls + TAIL).duration_since(first).as_secs_f64(),
            "frames": frames,
        });
        let bytes = serde_json::to_vec_pretty(&report).map_err(|error| error.to_string())?;
        fs::write(self.directory.join("timeline.json"), bytes).map_err(|error| error.to_string())
    }
}
