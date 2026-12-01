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
const MAX_FRAMES: usize = 160;

struct Frame {
    captured: Instant,
    size: [u32; 2],
    pixels: Vec<u32>,
}

pub struct Recorder {
    directory: PathBuf,
    started: Instant,
    viewport: Option<ViewportId>,
    controls: Option<Instant>,
    frames: Vec<Frame>,
}

impl Recorder {
    pub fn from_environment() -> Option<Self> {
        let directory = std::env::var_os("MMB_SPLASH_RECORD_TO")?.into();
        Some(Self {
            directory,
            started: Instant::now(),
            viewport: None,
            controls: None,
            frames: Vec::new(),
        })
    }

    pub fn presented(
        &mut self,
        id: ViewportId,
        splash: bool,
        size: [u32; 2],
        pixels: &[u32],
    ) -> Result<(), String> {
        if *self.viewport.get_or_insert(id) != id {
            return Ok(());
        }
        let now = Instant::now();
        if self.frames.is_empty() && !splash {
            return Err("The first presented frame did not show an enabled splash.".into());
        }
        if !splash {
            self.controls.get_or_insert(now);
        }
        if self.frames.len() == MAX_FRAMES {
            return Err("The splash recording exceeded its frame limit.".into());
        }
        self.frames.push(Frame {
            captured: now,
            size,
            pixels: pixels.to_vec(),
        });
        Ok(())
    }

    pub fn deadline(&self) -> Instant {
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
            let file =
                File::create(self.directory.join(&name)).map_err(|error| error.to_string())?;
            let mut encoder = png::Encoder::new(BufWriter::new(file), frame.size[0], frame.size[1]);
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
            frames.push(serde_json::json!({
                "file": name,
                "time_seconds": frame.captured.duration_since(first).as_secs_f64(),
                "size": frame.size,
            }));
        }
        let report = serde_json::json!({
            "version": crate::VERSION,
            "renderer": "CPU / Windows GDI",
            "source": "simulated monitors in an isolated demo session",
            "first_visible_seconds": first.duration_since(self.started).as_secs_f64(),
            "controls_seconds": controls.duration_since(first).as_secs_f64(),
            "end_seconds": (controls + TAIL).duration_since(first).as_secs_f64(),
            "frames": frames,
        });
        let bytes = serde_json::to_vec_pretty(&report).map_err(|error| error.to_string())?;
        fs::write(self.directory.join("timeline.json"), bytes).map_err(|error| error.to_string())
    }
}
