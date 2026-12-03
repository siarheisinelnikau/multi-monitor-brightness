//! Lifetime and input for the launch and tray scene.
use crate::{
    model::Settings,
    splash_scene::{Artwork, Track},
};
use egui::{Context, Id};
use std::time::{Duration, Instant};

const DURATION: Duration = Duration::from_millis(2130);
const FRAME_INTERVAL: Duration = Duration::from_millis(20);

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
    DismissedByInput,
    Scene(f32),
}

impl Frame {
    pub fn blocks_input(self) -> bool {
        self != Self::Inactive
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
    sequence: u64,
    artwork: Option<Artwork>,
    tracks: [Option<Track>; 2],
    #[cfg(feature = "tray-smoke-test")]
    painted: usize,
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
            self.sequence += 1;
        } else {
            self.close(window);
        }
    }

    pub fn close(&mut self, window: Window) {
        if self.window == Some(window) {
            self.window = None;
            self.first_frame = None;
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

    pub fn frame(&mut self, ctx: &Context, window: Window) -> Frame {
        self.tracks = [None; 2];
        #[cfg(feature = "ui-capture")]
        if window == Window::Brightness
            && std::env::var_os("MMB_CAPTURE_TO").is_some()
            && std::env::var("MMB_CAPTURE_TAB").as_deref() == Ok("splash")
        {
            return Frame::Scene(0.68);
        }
        if self.window != Some(window) {
            return Frame::Inactive;
        }
        let Some(first_frame) = self.first_frame else {
            // The input that activated the window may be in this pass.
            ctx.request_repaint_after(FRAME_INTERVAL);
            return Frame::Scene(0.0);
        };
        let input = ctx.input(|input| {
            input.events.iter().any(|event| {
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
            })
        });
        if input {
            self.close(window);
            ctx.request_repaint();
            return Frame::DismissedByInput;
        }
        let elapsed = first_frame.elapsed();
        if elapsed >= DURATION {
            self.close(window);
            return Frame::Inactive;
        }
        ctx.request_repaint_after(FRAME_INTERVAL.min(DURATION - elapsed));
        Frame::Scene(elapsed.div_duration_f32(DURATION))
    }

    pub fn paint(&mut self, ctx: &Context, frame: Frame) {
        if let Frame::Scene(progress) = frame {
            ctx.data_mut(|data| data.insert_temp(paint_marker(), self.sequence));
            self.artwork
                .get_or_insert_with(|| Artwork::load(ctx))
                .paint(ctx, progress, self.tracks);
        }
    }

    pub fn track(&mut self, bounds: egui::Rect, level: u8) {
        if self.is_open(Window::Brightness)
            && let Some(track) = self.tracks.iter_mut().find(|track| track.is_none())
        {
            *track = Some(Track {
                bounds,
                level: f32::from(level) / 100.0,
            });
        }
    }
}

pub fn paint_marker() -> Id {
    Id::unique("painted-splash")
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

    #[test]
    fn activation_input_leaves_first_frame_visible_then_fresh_input_skips() {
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
            let input = egui::RawInput {
                focused: true,
                events: vec![event],
                ..egui::RawInput::default()
            };
            let mut opening = context.run_ui(input.clone(), |ui| {
                assert_eq!(splash.frame(ui.ctx(), window), Frame::Scene(0.0));
            });
            opening.textures_delta.clear();
            splash.presented(2, Instant::now());
            let context = Context::default();
            let mut dismissed = context.run_ui(input, |ui| {
                let dismiss = splash.frame(ui.ctx(), window);
                assert_eq!(dismiss, Frame::DismissedByInput);
                dismiss.protect_controls(ui);
                assert!(!ui.is_enabled());
                assert_eq!(splash.frame(ui.ctx(), window), Frame::Inactive);
            });
            // These passes exercise input without attaching a renderer.
            dismissed.textures_delta.clear();
        }
    }
}
