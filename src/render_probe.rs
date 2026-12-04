//! Opt-in native renderer regression. Input is synthetic egui input, never OS input.
use super::*;

type Baseline = (u64, u64, u64, u64, usize);

#[derive(Default)]
pub(super) struct SplashTrace {
    first_scene: Option<Instant>,
    first_content: Option<Instant>,
    frames: u64,
}

impl SplashTrace {
    pub fn presented(&mut self, showing: bool) {
        if showing {
            self.first_scene.get_or_insert_with(Instant::now);
            self.frames += 1;
        } else {
            self.first_content.get_or_insert_with(Instant::now);
        }
    }

    fn visible_ms(&self) -> Option<f64> {
        Some(milliseconds(
            self.first_content?
                .checked_duration_since(self.first_scene?)?,
        ))
    }
}

fn milliseconds(time: Duration) -> f64 {
    time.as_secs_f64() * 1_000.0
}

pub(super) struct Probe {
    mode: String,
    started: Instant,
    baseline: Option<HashMap<ViewportId, Baseline>>,
    next_input: Instant,
    dragging: bool,
    skip_sent: Option<Instant>,
    placement_started: bool,
    pub report: Option<serde_json::Value>,
}

impl Probe {
    pub fn new() -> Result<Option<Self>, String> {
        let Some(mode) = std::env::var_os("MMB_RENDER_TEST") else {
            return Ok(None);
        };
        let mode = mode.to_string_lossy().into_owned();
        if !std::env::args().any(|a| a == "--demo")
            || ![
                "hidden",
                "settings",
                "popup",
                "slider",
                "splash",
                "splash-skip",
                "splash-disabled",
                "splash-reduced",
                "move-settings",
                "move-popup",
                "restore-settings",
                "restore-popup",
            ]
            .contains(&mode.as_str())
        {
            return Err(
                "Renderer probes require --demo and a supported MMB_RENDER_TEST mode.".into(),
            );
        }
        let started = Instant::now();
        Ok(Some(Self {
            mode,
            started,
            baseline: None,
            next_input: started,
            dragging: false,
            skip_sent: None,
            placement_started: false,
            report: None,
        }))
    }

    pub fn next(&self) -> Instant {
        if self.placement_mode() {
            return self.next_input;
        }
        if self.baseline.is_none() {
            self.started + Duration::from_secs(3)
        } else if self.mode == "slider" {
            self.next_input
        } else {
            self.started + Duration::from_secs(8)
        }
    }

    pub fn tick(&mut self, host: &mut Host, event_loop: &ActiveEventLoop) {
        if self.placement_mode() {
            self.placement_tick(host, event_loop);
            return;
        }
        let now = Instant::now();
        let elapsed = now.duration_since(self.started);
        if elapsed < Duration::from_secs(3) {
            if self.mode == "splash-skip"
                && self.skip_sent.is_none()
                && let Some((id, view)) = host.views.iter_mut().find(|(_, view)| {
                    view.stats.splash.first_scene.is_some_and(|first| {
                        now.saturating_duration_since(first) >= Duration::from_millis(250)
                    })
                })
            {
                let id = *id;
                view.input.egui_input_mut().events.push(egui::Event::Key {
                    key: egui::Key::Escape,
                    physical_key: Some(egui::Key::Escape),
                    pressed: true,
                    repeat: false,
                    modifiers: egui::Modifiers::NONE,
                });
                self.skip_sent = Some(now);
                host.schedule(id, now);
            }
            return;
        }
        if self.baseline.is_none() {
            self.baseline = Some(
                host.views
                    .iter()
                    .map(|(id, v)| {
                        (
                            *id,
                            (
                                v.stats.rasterized,
                                v.stats.ui_passes,
                                v.stats.logic_passes,
                                v.stats.retained_presentations,
                                v.stats.times_ms.len(),
                            ),
                        )
                    })
                    .collect(),
            );
        }
        if elapsed >= Duration::from_secs(8) {
            let views: Vec<_> = host.views.iter().map(|(id,v)| {
                let (raster,ui,logic,present,times) = self.baseline.as_ref().unwrap().get(id).copied().unwrap_or_default();
                let mut ms = v.stats.times_ms[times..].to_vec();
                ms.sort_by(f64::total_cmp);
                let n = ms.len();
                serde_json::json!({"title":v.window.title(), "visible":v.window.is_visible(),
                    "rasterized":v.stats.rasterized-raster, "ui_passes":v.stats.ui_passes-ui,
                    "logic_passes":v.stats.logic_passes-logic,
                    "retained_presentations":v.stats.retained_presentations-present,
                    "hidden_paints":v.stats.hidden_paints,
                    "frame_median_ms":ms.get(n/2), "frame_p95_ms":ms.get(n.saturating_sub(1)*95/100),
                    "frame_max_ms":ms.last()})
            }).collect();
            let rasterized: u64 = views
                .iter()
                .map(|v| v["rasterized"].as_u64().unwrap())
                .sum();
            let hidden_paints: u64 = views
                .iter()
                .map(|v| v["hidden_paints"].as_u64().unwrap())
                .sum();
            let ui_passes: u64 = views.iter().map(|v| v["ui_passes"].as_u64().unwrap()).sum();
            let visible = views.iter().any(|v| v["visible"] == true);
            let splash = host
                .views
                .values()
                .find(|view| view.window.is_visible() == Some(true))
                .map(|view| &view.stats.splash);
            let visible_ms = splash.and_then(SplashTrace::visible_ms);
            let first_present_ms = splash
                .and_then(|trace| trace.first_scene.or(trace.first_content))
                .map(|first| milliseconds(first.duration_since(self.started)));
            let splash_frames = splash.map_or(0, |trace| trace.frames);
            let skip_latency_ms = splash
                .and_then(|trace| trace.first_content)
                .zip(self.skip_sent)
                .and_then(|(content, skip)| content.checked_duration_since(skip))
                .map(milliseconds);
            let splash_passed = match self.mode.as_str() {
                "splash" => {
                    visible_ms.is_some_and(|ms| (1_650.0..=2_100.0).contains(&ms))
                        && splash_frames > 20
                }
                // A key runs the ending, which lasts a fixed third of a second.
                "splash-skip" => {
                    visible_ms.is_some_and(|ms| ms < 900.0)
                        && skip_latency_ms.is_some_and(|ms| ms < 480.0)
                }
                "splash-disabled" | "splash-reduced" => {
                    splash_frames == 0 && first_present_ms.is_some()
                }
                _ => true,
            };
            let passed = hidden_paints == 0
                && splash_passed
                && if self.mode == "slider" {
                    visible && rasterized >= 10
                } else {
                    rasterized == 0 && ui_passes == 0 && (visible == (self.mode != "hidden"))
                };
            self.report = Some(serde_json::json!({"mode":self.mode,"passed":passed,
                "warmup_seconds":3,"sample_seconds":5,"views":views,
                "splash_frames":splash_frames, "splash_visible_ms":visible_ms,
                "first_present_ms":first_present_ms, "skip_latency_ms":skip_latency_ms,
                "input":"controlled egui input; simulated monitors; native pointer ignored; no OS input injection"}));
            if !passed {
                host.error = Some(format!("Renderer probe failed: {:?}", self.report));
            }
            event_loop.exit();
            return;
        }
        if self.mode == "slider" && now >= self.next_input {
            let slider = host.ctx.data(|data| {
                data.get_temp::<(ViewportId, egui::Rect, u8)>(egui::Id::unique(
                    "render-probe-slider",
                ))
            });
            if let Some((id, rect, _)) = slider {
                let fraction = 0.2 + 0.6 * ((elapsed.as_secs_f32() - 3.0) / 5.0).clamp(0.0, 1.0);
                let pos = egui::pos2(egui::lerp(rect.x_range(), fraction), rect.center().y);
                let view = host.views.get_mut(&id).unwrap();
                view.input
                    .egui_input_mut()
                    .events
                    .push(egui::Event::PointerMoved(pos));
                if !self.dragging {
                    view.input
                        .egui_input_mut()
                        .events
                        .push(egui::Event::PointerButton {
                            pos,
                            button: egui::PointerButton::Primary,
                            pressed: true,
                            modifiers: Default::default(),
                        });
                    self.dragging = true;
                }
                host.schedule(id, now);
            }
            self.next_input = now + Duration::from_millis(16);
        }
    }

    fn placement_mode(&self) -> bool {
        self.mode.starts_with("move-") || self.mode.starts_with("restore-")
    }

    fn placement_tick(&mut self, host: &mut Host, event_loop: &ActiveEventLoop) {
        use winit::dpi::{LogicalSize, PhysicalPosition};

        let now = Instant::now();
        if now < self.next_input {
            return;
        }
        let settings = self.mode.ends_with("-settings");
        let view = host.views.iter_mut().find_map(|(id, view)| {
            let expected = (*id == ViewportId::ROOT) == settings;
            (expected && view.window.is_visible() == Some(true)).then_some(view)
        });
        let Some(view) = view else {
            if self.started.elapsed() > Duration::from_secs(8) {
                host.fail(
                    event_loop,
                    "The placement test window did not appear".into(),
                );
            }
            self.next_input = now + Duration::from_millis(100);
            return;
        };
        if !self.placement_started {
            self.placement_started = true;
            if self.mode.starts_with("move-") {
                let origin = view
                    .window
                    .current_monitor()
                    .map_or_else(PhysicalPosition::default, |monitor| monitor.position());
                // Feed native move/resize notifications through the production observer.
                // The popup is marked as a manual move without synthesizing system mouse input.
                view.moving_popup = !settings;
                view.window
                    .set_outer_position(PhysicalPosition::new(origin.x + 96, origin.y + 120));
                if settings {
                    let _ = view
                        .window
                        .request_inner_size(LogicalSize::new(548.0, 486.0));
                }
            }
            self.next_input = now + Duration::from_secs(2);
            return;
        }
        let Ok(origin) = view.window.outer_position() else {
            host.fail(
                event_loop,
                "Windows did not report the placement test window origin".into(),
            );
            return;
        };
        let position = [origin.x, origin.y];
        let outer_width = view.window.outer_size().width;
        let size = view
            .window
            .inner_size()
            .to_logical::<f64>(view.window.scale_factor());
        self.report = Some(serde_json::json!({
            "mode": self.mode,
            "position": position,
            "size": [size.width.round(), size.height.round()],
            "dpi_scale": view.window.scale_factor(),
            "passed": crate::platform::window_can_be_remembered(position, outer_width),
            "input": "native window move/resize events; no simulated OS mouse input",
        }));
        event_loop.exit();
    }
}
