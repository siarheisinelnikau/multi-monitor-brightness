//! Branded launch artwork and a finite, input-dismissible reveal.
use egui::{
    Align2, Color32, Context, FontId, Id, LayerId, Order, Pos2, Rect, Stroke, StrokeKind,
    TextureHandle, Vec2, pos2, vec2,
};
use std::{
    io::Cursor,
    time::{Duration, Instant},
};

const DURATION: Duration = Duration::from_millis(1240);
const ART: &[u8] = include_bytes!("../assets/splash-monitors.png");
const UV: Rect = Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0));
const BACKDROP: Color32 = Color32::from_rgb(6, 12, 27);
const LIGHTS: [Color32; 3] = [
    Color32::from_rgb(238, 171, 106),
    Color32::from_rgb(112, 205, 255),
    Color32::from_rgb(145, 157, 255),
];

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Window {
    Brightness,
    Settings,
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
    icon: Option<TextureHandle>,
    artwork: Option<TextureHandle>,
    #[cfg(feature = "tray-smoke-test")]
    painted: usize,
}

impl Splash {
    pub fn from_launch(
        start_in_tray: bool,
        window: Window,
        settings: &crate::model::Settings,
    ) -> Self {
        let mut splash = Self::default();
        if !start_in_tray && std::env::var_os("MMB_CAPTURE_TO").is_none() {
            splash.open(window, settings.splash_on_launch, settings.reduced_motion);
        }
        splash
    }

    pub fn open(&mut self, window: Window, enabled: bool, reduced_motion: bool) {
        self.window = (enabled && !reduced_motion && system_animates()).then_some(window);
        self.first_frame = None;
    }

    pub fn close(&mut self, window: Window) {
        if self.window == Some(window) {
            self.window = None;
        }
    }

    pub fn frame(&mut self, ctx: &Context, window: Window) -> Frame {
        #[cfg(feature = "ui-capture")]
        if window == Window::Brightness
            && std::env::var_os("MMB_CAPTURE_TO").is_some()
            && std::env::var("MMB_CAPTURE_TAB").as_deref() == Ok("splash")
        {
            return Frame::Scene(0.65);
        }
        if self.window != Some(window) {
            return Frame::Inactive;
        }
        let input = ctx.input(|input| {
            input.pointer.any_pressed()
                || input.events.iter().any(|event| {
                    matches!(
                        event,
                        egui::Event::Key { pressed: true, .. }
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
        #[cfg(feature = "tray-smoke-test")]
        if self.first_frame.is_none() {
            self.painted += 1;
        }
        let elapsed = self.first_frame.get_or_insert_with(Instant::now).elapsed();
        if elapsed >= DURATION {
            self.close(window);
            return Frame::Inactive;
        }
        ctx.request_repaint_after(Duration::from_millis(24).min(DURATION - elapsed));
        Frame::Scene(elapsed.as_secs_f32() / DURATION.as_secs_f32())
    }

    pub fn paint(&mut self, ctx: &Context, frame: Frame) {
        let Frame::Scene(progress) = frame else {
            return;
        };
        #[cfg(any(feature = "render-smoke-test", feature = "ui-capture"))]
        ctx.data_mut(|data| data.insert_temp(paint_marker(), true));

        let viewport = ctx.viewport_rect();
        let lift = smooth_phase(progress, 0.70, 1.0);
        let sheet = viewport.translate(vec2(0.0, -viewport.height() * lift));
        let painter = ctx.layer_painter(LayerId::new(Order::Tooltip, Id::unique("launch-splash")));
        painter.rect_filled(sheet, 0.0, BACKDROP);

        let width = (viewport.width() - 34.0)
            .min(506.0)
            .min((viewport.height() - 145.0) * 1.5)
            .max(1.0);
        let panel =
            Rect::from_center_size(sheet.center() + vec2(0.0, 9.0), vec2(width, width / 1.5));
        let art = self.artwork.get_or_insert_with(|| {
            ctx.load_texture(
                "monitor-splash-artwork",
                decode_artwork(),
                egui::TextureOptions::LINEAR,
            )
        });
        let drift = smooth_phase(progress, 0.0, 0.58);
        let artwork_bounds = panel
            .expand(7.0)
            .translate(vec2(5.5 * (1.0 - drift), 5.0 * (1.0 - drift)));
        let art_painter = painter.with_clip_rect(panel.intersect(viewport));
        art_painter.image(
            art.id(),
            artwork_bounds,
            UV,
            Color32::from_rgb(125, 141, 174),
        );

        let sweep = smooth_phase(progress, 0.09, 0.61);
        let illuminated = panel.left() + panel.width() * sweep;
        if sweep > 0.0 {
            let light_clip = Rect::from_min_max(panel.min, pos2(illuminated, panel.bottom()));
            art_painter.with_clip_rect(light_clip).image(
                art.id(),
                artwork_bounds,
                UV,
                Color32::WHITE,
            );
            if sweep < 1.0 {
                let glow = Color32::from_rgba_unmultiplied(128, 205, 255, 104);
                art_painter.line_segment(
                    [
                        pos2(illuminated, panel.top()),
                        pos2(illuminated, panel.bottom()),
                    ],
                    Stroke::new(1.15, glow),
                );
            }
        }
        painter.rect_stroke(
            panel,
            0.0,
            Stroke::new(1.0, Color32::from_rgb(39, 57, 84)),
            StrokeKind::Inside,
        );

        let text = Color32::from_rgb(237, 243, 254);
        let subdued = Color32::from_rgb(163, 183, 212);
        let icon = self.icon.get_or_insert_with(|| {
            ctx.load_texture(
                "application-mark",
                egui::ColorImage::from_rgba_unmultiplied([64, 64], &crate::icon::rgba(64)),
                egui::TextureOptions::LINEAR,
            )
        });
        painter.image(
            icon.id(),
            Rect::from_center_size(
                pos2(panel.center().x, panel.top() - 58.0),
                Vec2::splat(28.0),
            ),
            UV,
            Color32::WHITE,
        );
        painter.text(
            pos2(panel.center().x, panel.top() - 27.0),
            Align2::CENTER_CENTER,
            "Multi-Monitor Brightness",
            FontId::proportional(if viewport.width() < 430.0 { 19.0 } else { 23.0 }),
            text,
        );
        for (index, color) in LIGHTS.into_iter().enumerate() {
            let start = 0.18 + index as f32 * 0.11;
            let level = smooth_phase(progress, start, start + 0.20);
            let center = pos2(
                panel.center().x + (index as f32 - 1.0) * 35.0,
                panel.bottom() + 16.0,
            );
            let bar = Rect::from_center_size(center, vec2(26.0, 2.0));
            painter.rect_filled(bar, 1.0, Color32::from_rgb(43, 62, 93));
            painter.rect_filled(
                Rect::from_min_size(bar.min, vec2(5.0 + 21.0 * level, 2.0)),
                1.0,
                color,
            );
        }
        painter.text(
            pos2(panel.center().x, panel.bottom() + 35.0),
            Align2::CENTER_CENTER,
            crate::i18n::current(ctx).text("Click or press any key to skip"),
            FontId::proportional(11.0),
            subdued,
        );

        if lift > 0.0 && sheet.bottom() > viewport.top() {
            painter.hline(
                viewport.x_range(),
                sheet.bottom() - 0.5,
                Stroke::new(1.0, LIGHTS[1].gamma_multiply(0.68 * (1.0 - lift))),
            );
        }
    }
}

fn smooth_phase(progress: f32, start: f32, end: f32) -> f32 {
    let fraction = ((progress - start) / (end - start)).clamp(0.0, 1.0);
    fraction * fraction * (3.0 - 2.0 * fraction)
}

fn decode_artwork() -> egui::ColorImage {
    let mut reader = png::Decoder::new(Cursor::new(ART))
        .read_info()
        .expect("read embedded splash artwork");
    let mut pixels = vec![
        0;
        reader
            .output_buffer_size()
            .expect("splash artwork fits memory")
    ];
    let frame = reader
        .next_frame(&mut pixels)
        .expect("decode embedded splash artwork");
    assert_eq!(frame.color_type, png::ColorType::Rgb);
    assert_eq!(frame.bit_depth, png::BitDepth::Eight);
    egui::ColorImage::from_rgb(
        [frame.width as usize, frame.height as usize],
        &pixels[..frame.buffer_size()],
    )
}

#[cfg(any(feature = "render-smoke-test", feature = "ui-capture"))]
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
    fn embedded_artwork_decodes_at_its_expected_size() {
        let image = decode_artwork();
        assert_eq!(image.size, [756, 504]);
        assert!(
            image
                .pixels
                .iter()
                .any(|pixel| pixel.b() > 200 && pixel.r() < 120)
        );
    }

    #[test]
    fn pointer_and_keyboard_dismiss_the_scene_before_controls_can_receive_the_input() {
        let window = Window::Brightness;
        for event in [
            egui::Event::PointerButton {
                pos: pos2(20.0, 20.0),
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
            let ctx = Context::default();
            let mut splash = Splash {
                window: Some(window),
                ..Splash::default()
            };
            let input = egui::RawInput {
                events: vec![event],
                ..egui::RawInput::default()
            };
            let mut frame = ctx.run_ui(input, |ui| {
                let dismiss = splash.frame(ui.ctx(), window);
                assert_eq!(dismiss, Frame::DismissedByInput);
                dismiss.protect_controls(ui);
                assert!(!ui.is_enabled());
                assert_eq!(splash.frame(ui.ctx(), window), Frame::Inactive);
            });
            frame.textures_delta.clear();
        }
    }
}
