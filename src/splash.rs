//! A finite branded reveal on the first frame of an explicitly opened window.
use egui::{Align2, Color32, Context, FontId, Id, LayerId, Order, Rect, TextureHandle, Vec2};
use std::time::{Duration, Instant};

const REVEAL_TIME: Duration = Duration::from_millis(220);

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Window {
    Brightness,
    Settings,
}

#[derive(Default)]
pub struct Splash {
    window: Option<Window>,
    first_frame: Option<Instant>,
    icon: Option<TextureHandle>,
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

    pub fn paint(&mut self, ctx: &Context, window: Window, theme: crate::theme::Theme) {
        let preview = cfg!(feature = "ui-capture")
            && window == Window::Brightness
            && std::env::var_os("MMB_CAPTURE_TO").is_some()
            && std::env::var("MMB_CAPTURE_TAB").as_deref() == Ok("splash");
        if self.window != Some(window) && !preview {
            return;
        }
        let progress = if preview {
            0.0
        } else {
            #[cfg(feature = "tray-smoke-test")]
            if self.first_frame.is_none() {
                self.painted += 1;
            }
            let first_frame = self.first_frame.get_or_insert_with(Instant::now);
            first_frame.elapsed().as_secs_f32() / REVEAL_TIME.as_secs_f32()
        };
        let interacting = ctx.input(|input| {
            input.pointer.any_pressed()
                || input
                    .events
                    .iter()
                    .any(|event| matches!(event, egui::Event::Key { pressed: true, .. }))
        });
        if progress >= 1.0 || interacting {
            self.close(window);
            return;
        }
        let opacity = 1.0 - progress.powi(2);
        let palette = theme.palette();
        let screen = ctx.viewport_rect();
        let center = screen.center();
        let painter = ctx.layer_painter(LayerId::new(Order::Tooltip, Id::unique("launch-splash")));
        let icon = self.icon.get_or_insert_with(|| {
            ctx.load_texture(
                "application-mark",
                egui::ColorImage::from_rgba_unmultiplied([64, 64], &crate::icon::rgba(64)),
                egui::TextureOptions::LINEAR,
            )
        });
        painter.rect_filled(screen, 0.0, palette.bg.gamma_multiply(opacity));
        painter.image(
            icon.id(),
            Rect::from_center_size(center - Vec2::new(0.0, 15.0), Vec2::splat(56.0)),
            Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)),
            Color32::WHITE.gamma_multiply(opacity),
        );
        painter.text(
            center + Vec2::new(0.0, 24.0),
            Align2::CENTER_TOP,
            "Multi-Monitor Brightness",
            FontId::proportional(17.0),
            palette.text.gamma_multiply(opacity),
        );
        if !preview {
            ctx.request_repaint_after(Duration::from_millis(16));
        }
    }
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
