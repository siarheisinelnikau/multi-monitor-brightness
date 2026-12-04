//! Lifetime, clock and input for the launch and tray scene.
use crate::{
    model::Settings,
    splash_scene::{self, DISMISS, END, Layout, Moment},
};
use egui::{Context, Id, LayerId, emath::TSTransform};
use std::time::{Duration, Instant};

const FRAME_INTERVAL: Duration = Duration::from_millis(15);
/// A cold start lays out the whole application in its first frames, and a scene started during
/// them would jump over its opening. The scene waits on its first frame until this many frames
/// arrive at most `SETTLE_GAP` apart, or until `SETTLE_LIMIT` has passed.
const SETTLE_FRAMES: u8 = 3;
const SETTLE_GAP: Duration = Duration::from_millis(40);
const SETTLE_LIMIT: Duration = Duration::from_millis(250);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Window {
    Brightness,
    Settings,
}

#[derive(Clone, Copy, Debug)]
pub enum Origin {
    Launch,
    Tray,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Frame {
    Inactive,
    Scene(Moment),
}

impl Frame {
    pub fn blocks_input(self) -> bool {
        self != Self::Inactive
    }

    /// Whether the scene hides the controls completely and is not about to reveal them.
    pub fn covers_controls(self) -> bool {
        matches!(self, Self::Scene(moment) if moment.controls_hidden())
    }

    pub fn protect_controls(self, ui: &mut egui::Ui) {
        if self.blocks_input() {
            ui.visuals_mut().disabled_alpha = 1.0;
            ui.disable();
        }
    }
}

#[derive(Default)]
pub struct Splash {
    window: Option<Window>,
    first_frame: Option<Instant>,
    /// When the scene's clock started, once frames came steadily.
    clock: Option<Instant>,
    last_pass: Option<Instant>,
    steady: u8,
    dismissed_at: Option<Instant>,
    sequence: u64,
    /// A shape at the bottom of the controls' layer, filled with the window color while the
    /// controls are scaled so that no unpainted border shows around them.
    underlay: Option<egui::layers::ShapeIdx>,
    #[cfg(feature = "tray-smoke-test")]
    painted: usize,
}

/// The scene's time on the wall clock. A late paint skips frames rather than stretching the
/// intro, and a click runs the ending from wherever the scene is.
fn moment(clock: Instant, dismissed_at: Option<Instant>, now: Instant) -> Moment {
    let millis = |since: Instant| now.saturating_duration_since(since).as_secs_f32() * 1000.0;
    Moment {
        millis: millis(clock).min(END),
        dismissed: dismissed_at.map_or(0.0, |at| (millis(at) / DISMISS).min(1.0)),
    }
}

impl Splash {
    pub fn from_launch(start_in_tray: bool, window: Window, settings: &Settings) -> Self {
        let mut splash = Self::default();
        if !start_in_tray && std::env::var_os("MMB_CAPTURE_TO").is_none() {
            splash.open(window, Origin::Launch, settings);
        }
        splash
    }

    pub fn open(&mut self, window: Window, origin: Origin, settings: &Settings) {
        let enabled = match origin {
            Origin::Launch => settings.splash_on_launch,
            Origin::Tray => settings.splash_from_tray,
        };
        if enabled && !settings.reduced_motion && system_animates() {
            self.window = Some(window);
            self.first_frame = None;
            self.clock = None;
            self.last_pass = None;
            self.steady = 0;
            self.dismissed_at = None;
            self.sequence += 1;
        } else {
            self.close(window);
        }
    }

    pub fn close(&mut self, window: Window) {
        if self.window == Some(window) {
            self.window = None;
            self.first_frame = None;
            self.clock = None;
            self.last_pass = None;
            self.steady = 0;
            self.dismissed_at = None;
        }
    }

    pub fn is_open(&self, window: Window) -> bool {
        self.window == Some(window)
    }

    pub fn presented(&mut self, sequence: u64, presented_at: Instant) {
        if self.window.is_some() && self.sequence == sequence && self.first_frame.is_none() {
            self.first_frame = Some(presented_at);
            #[cfg(feature = "tray-smoke-test")]
            {
                self.painted += 1;
            }
        }
    }

    /// Called before a window builds its controls; answers whether the scene covers them.
    pub fn frame(&mut self, ctx: &Context, window: Window) -> Frame {
        // The controls' layer is shared by both windows; only a scene in progress scales it.
        ctx.set_transform_layer(LayerId::background(), TSTransform::IDENTITY);
        self.underlay = None;
        let frame = self.advance(ctx, window);
        if frame != Frame::Inactive {
            self.underlay = Some(
                ctx.layer_painter(LayerId::background())
                    .add(egui::Shape::Noop),
            );
        }
        frame
    }

    fn advance(&mut self, ctx: &Context, window: Window) -> Frame {
        #[cfg(feature = "ui-capture")]
        if window == Window::Brightness
            && std::env::var_os("MMB_CAPTURE_TO").is_some()
            && std::env::var("MMB_CAPTURE_TAB").as_deref() == Ok("splash")
        {
            let millis = std::env::var("MMB_CAPTURE_SPLASH_MS")
                .ok()
                .and_then(|value| value.parse::<f32>().ok())
                .map_or(900.0, |value| value.clamp(0.0, END));
            return Frame::Scene(Moment {
                millis,
                dismissed: 0.0,
            });
        }
        if self.window != Some(window) {
            return Frame::Inactive;
        }
        let Some(first_frame) = self.first_frame else {
            // The input that activated the window may be in this pass.
            ctx.request_repaint_after(FRAME_INTERVAL);
            return Frame::Scene(Moment::START);
        };
        let now = Instant::now();
        let skip = self.dismissed_at.is_none() && ctx.input(|input| input.events.iter().any(skips));
        let clock = match self.clock {
            Some(clock) => clock,
            None => {
                let steady = self
                    .last_pass
                    .is_some_and(|last| now.saturating_duration_since(last) <= SETTLE_GAP);
                self.steady = if steady { self.steady + 1 } else { 0 };
                self.last_pass = Some(now);
                if !skip
                    && self.steady < SETTLE_FRAMES
                    && now.saturating_duration_since(first_frame) < SETTLE_LIMIT
                {
                    ctx.request_repaint_after(FRAME_INTERVAL);
                    return Frame::Scene(Moment::START);
                }
                *self.clock.insert(now)
            }
        };
        if skip {
            self.dismissed_at = Some(now);
        }
        let moment = moment(clock, self.dismissed_at, now);
        if moment.finished() {
            self.close(window);
            ctx.request_repaint();
            return Frame::Inactive;
        }
        ctx.request_repaint_after(FRAME_INTERVAL);
        Frame::Scene(moment)
    }

    /// Called after a window built its controls; draws the scene over them.
    pub fn paint(&mut self, ctx: &Context, frame: Frame) {
        let Frame::Scene(moment) = frame else {
            return;
        };
        ctx.data_mut(|data| {
            data.insert_temp(paint_marker(), self.sequence);
            data.insert_temp(reveal_marker(), moment.content_scale().is_some());
        });
        if moment.content_scale().is_none() {
            // The opaque backdrop covers the controls, so the CPU renderer can skip them.
            ctx.graphics_mut(|layers| *layers.entry(LayerId::background()) = Default::default());
        }
        if let (Some(scale), Some(underlay)) = (moment.content_scale(), self.underlay) {
            // The controls step forward from behind the scene around the sun.
            let viewport = ctx.viewport_rect();
            let focus = Layout::new(viewport).focus();
            let transform = TSTransform::new(focus.to_vec2() * (1.0 - scale), scale);
            ctx.set_transform_layer(LayerId::background(), transform);
            let fill = if ctx.theme() == egui::Theme::Dark {
                crate::theme::Theme::Dark
            } else {
                crate::theme::Theme::Light
            }
            .palette()
            .bg;
            // The layer's transform scales the clip rectangle too, so widen both.
            let area = transform.inverse() * viewport;
            ctx.layer_painter(LayerId::background())
                .with_clip_rect(area)
                .set(underlay, egui::Shape::rect_filled(area, 0.0, fill));
        }
        splash_scene::paint(ctx, moment);
    }
}

/// A fresh press of a mouse button, a key or a touch runs the ending at once.
fn skips(event: &egui::Event) -> bool {
    matches!(
        event,
        egui::Event::PointerButton { pressed: true, .. }
            | egui::Event::Key {
                pressed: true,
                repeat: false,
                ..
            }
            | egui::Event::Touch {
                phase: egui::TouchPhase::Start,
                ..
            }
    )
}

pub fn paint_marker() -> Id {
    Id::unique("painted-splash")
}

/// Set while the iris reveals the controls: every primitive changes in those frames.
pub fn reveal_marker() -> Id {
    Id::unique("revealing-splash")
}

#[cfg(feature = "tray-smoke-test")]
impl Splash {
    pub fn first_frames(&self) -> usize {
        self.painted
    }

    pub fn motion_allowed() -> bool {
        system_animates()
    }
}

fn system_animates() -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        SPI_GETCLIENTAREAANIMATION, SystemParametersInfoW,
    };

    let mut enabled = 1_i32;
    // SAFETY: SPI_GETCLIENTAREAANIMATION writes a Win32 BOOL into the supplied storage.
    unsafe {
        SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            (&mut enabled as *mut i32).cast(),
            0,
        );
    }
    enabled != 0
}

#[cfg(test)]
impl Splash {
    pub fn expected_window(&self, window: Window, enabled: bool) {
        assert_eq!(self.window == Some(window), enabled && system_animates());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn press(event: egui::Event) -> egui::RawInput {
        egui::RawInput {
            focused: true,
            events: vec![event],
            ..egui::RawInput::default()
        }
    }

    #[test]
    fn activation_input_leaves_first_frame_visible_then_fresh_input_runs_the_ending() {
        let window = Window::Brightness;
        for event in [
            egui::Event::PointerButton {
                pos: egui::pos2(20.0, 20.0),
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            },
            egui::Event::Key {
                key: egui::Key::Escape,
                physical_key: Some(egui::Key::Escape),
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            },
        ] {
            let context = Context::default();
            let mut splash = Splash {
                window: Some(window),
                sequence: 2,
                ..Splash::default()
            };
            splash.presented(1, Instant::now());
            let mut opening = context.run_ui(press(event.clone()), |ui| {
                assert_eq!(splash.frame(ui.ctx(), window), Frame::Scene(Moment::START));
            });
            opening.textures_delta.clear();
            splash.presented(2, Instant::now());
            let context = Context::default();
            let mut skipped = context.run_ui(press(event), |ui| {
                let Frame::Scene(moment) = splash.frame(ui.ctx(), window) else {
                    panic!("the ending runs over the controls");
                };
                assert!(moment.dismissed < 0.5);
                Frame::Scene(moment).protect_controls(ui);
                assert!(!ui.is_enabled());
            });
            skipped.textures_delta.clear();
            assert!(splash.dismissed_at.is_some());
            // The ending lasts a fixed time, however late the next paint is.
            splash.dismissed_at = Some(Instant::now() - Duration::from_millis(DISMISS as u64));
            let mut finished = Context::default().run_ui(egui::RawInput::default(), |ui| {
                assert_eq!(splash.frame(ui.ctx(), window), Frame::Inactive);
            });
            finished.textures_delta.clear();
            assert!(!splash.is_open(window));
        }
    }

    #[test]
    fn the_scene_waits_for_steady_frames_but_never_long() {
        let window = Window::Brightness;
        let pass = |splash: &mut Splash| {
            let mut frame = Frame::Inactive;
            let mut output = Context::default().run_ui(egui::RawInput::default(), |ui| {
                frame = splash.frame(ui.ctx(), window);
            });
            output.textures_delta.clear();
            frame
        };
        let mut splash = Splash {
            window: Some(window),
            sequence: 1,
            ..Splash::default()
        };
        splash.presented(1, Instant::now());
        // Stalled first frames hold the opening instead of skipping it.
        for _ in 0..2 {
            splash.last_pass = Some(Instant::now() - Duration::from_millis(120));
            assert_eq!(pass(&mut splash), Frame::Scene(Moment::START));
            assert!(splash.clock.is_none());
        }
        for _ in 0..SETTLE_FRAMES {
            assert_eq!(pass(&mut splash), Frame::Scene(Moment::START));
        }
        assert!(splash.clock.is_some());
        let mut slow = Splash {
            window: Some(window),
            sequence: 1,
            ..Splash::default()
        };
        slow.presented(1, Instant::now() - SETTLE_LIMIT);
        slow.last_pass = Some(Instant::now() - Duration::from_millis(120));
        pass(&mut slow);
        assert!(slow.clock.is_some());
    }

    #[test]
    fn late_paint_does_not_extend_the_intro() {
        let start = Instant::now();
        let at = |millis: u64| moment(start, None, start + Duration::from_millis(millis));
        assert_eq!(at(250).millis, 250.0);
        assert!(!at(END as u64 - 1).finished());
        assert!(at(END as u64).finished());
        assert_eq!(at(3_000).millis, END);
        let skipped = moment(
            start,
            Some(start + Duration::from_millis(100)),
            start + Duration::from_millis(100 + DISMISS as u64 / 2),
        );
        assert!((skipped.dismissed - 0.5).abs() < 0.01 && !skipped.finished());
    }

    #[test]
    fn controls_stay_hidden_until_the_iris_and_settle_unscaled() {
        let context = Context::default();
        let mut splash = Splash {
            window: Some(Window::Brightness),
            sequence: 1,
            ..Splash::default()
        };
        splash.presented(1, Instant::now() - Duration::from_millis(600));
        let mut covered = context.run_ui(egui::RawInput::default(), |ui| {
            let frame = splash.frame(ui.ctx(), Window::Brightness);
            let Frame::Scene(moment) = frame else {
                panic!("the scene covers the controls");
            };
            assert!(moment.content_scale().is_none());
            splash.paint(ui.ctx(), frame);
            assert!(
                ui.ctx()
                    .layer_transform_to_global(LayerId::background())
                    .is_none()
            );
        });
        covered.textures_delta.clear();
        splash.clock = Some(Instant::now() - Duration::from_millis(END as u64 - 120));
        let mut opening = context.run_ui(egui::RawInput::default(), |ui| {
            let frame = splash.frame(ui.ctx(), Window::Brightness);
            splash.paint(ui.ctx(), frame);
            let scale = ui
                .ctx()
                .layer_transform_to_global(LayerId::background())
                .unwrap()
                .scaling;
            assert!((0.92..1.0).contains(&scale));
        });
        opening.textures_delta.clear();
        splash.clock = Some(Instant::now() - Duration::from_millis(END as u64));
        let mut done = context.run_ui(egui::RawInput::default(), |ui| {
            assert_eq!(splash.frame(ui.ctx(), Window::Brightness), Frame::Inactive);
            assert!(
                ui.ctx()
                    .layer_transform_to_global(LayerId::background())
                    .is_none()
            );
        });
        done.textures_delta.clear();
    }
}
