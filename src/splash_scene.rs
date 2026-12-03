//! Animates the light emitted by two displays and transitions to the live brightness tracks.
use crate::theme::{Palette, Theme};
use egui::{
    Align2, Color32, Context, FontId, Id, LayerId, Mesh, Order, Painter, Pos2, Rect, Shape, Stroke,
    TextureHandle, TextureOptions, pos2, vec2,
};
use std::io::Cursor;

const UV: Rect = Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0));
// The luminous glass, in the coordinates of each cropped product photograph.
const SCREENS: [Rect; 2] = [
    Rect::from_min_max(pos2(0.035, 0.019), pos2(0.966, 0.85)),
    Rect::from_min_max(pos2(0.036, 0.065), pos2(0.964, 0.704)),
];

#[derive(Clone, Copy, Debug)]
pub struct Track {
    pub bounds: Rect,
    pub level: f32,
}

pub struct Artwork {
    room: TextureHandle,
    displays: [TextureHandle; 2],
}

impl Artwork {
    pub fn load(ctx: &Context) -> Self {
        Self {
            room: texture(
                ctx,
                "light-laboratory",
                include_bytes!("../assets/splash-laboratory.png"),
            ),
            displays: [
                texture(
                    ctx,
                    "light-laboratory-portrait",
                    include_bytes!("../assets/splash-laboratory-portrait.png"),
                ),
                texture(
                    ctx,
                    "light-laboratory-wide",
                    include_bytes!("../assets/splash-laboratory-wide.png"),
                ),
            ],
        }
    }

    pub fn paint(&self, ctx: &Context, progress: f32, tracks: [Option<Track>; 2]) {
        let viewport = ctx.viewport_rect();
        let painter = ctx
            .layer_painter(LayerId::new(Order::Tooltip, Id::unique("launch-splash")))
            .with_clip_rect(viewport);
        let dark = ctx.theme() == egui::Theme::Dark;
        let palette = if dark { Theme::Dark } else { Theme::Light }.palette();
        let fade = 1.0 - ease(progress, 0.77, 0.92);
        let backing = 1.0 - ease(progress, 0.87, 0.99);
        painter.rect_filled(viewport, 0.0, palette.bg.gamma_multiply(backing));
        let room_tint = if dark {
            Color32::from_gray(134).gamma_multiply(fade)
        } else {
            Color32::from_rgb(230, 238, 255).gamma_multiply(0.35 * fade)
        };
        painter.image(
            self.room.id(),
            viewport.expand(15.0).translate(vec2(-5.0, 0.0)),
            UV,
            room_tint,
        );

        let width = viewport.width().min(900.0);
        let height = viewport.height();
        let portrait = ease(progress, 0.05, 0.39);
        let wide = ease(progress, 0.28, 0.62);
        let sync = ease(progress, 0.61, 0.77);
        let transfer = ease(progress, 0.77, 0.96);
        let center = viewport.center();
        let poses = [
            center
                + vec2(
                    width * (-0.19 - 0.019 * portrait),
                    height * (-0.105 - 0.038 * portrait),
                ),
            center
                + vec2(
                    width * (0.109 + 0.025 * wide),
                    height * (0.12 + 0.024 * wide - 0.027 * sync),
                ),
        ];
        let brightness = [
            0.12 + 0.66 * portrait + 0.19 * sync,
            0.10 + 0.68 * wide + 0.19 * sync,
        ];
        let widths = [0.34 + 0.030 * portrait, 0.64 + 0.052 * wide];
        let display_alpha = 1.0 - ease(progress, 0.80, 0.91);
        for (index, track) in tracks.into_iter().enumerate() {
            let display = &self.displays[index];
            let pose = poses[index];
            let natural_width = (width * widths[index]).min(height * 0.46 * display.aspect_ratio());
            let end = track.map_or(pose + vec2(0.0, 22.0), |target| target.bounds.center());
            let position = pose.lerp(end, transfer * 0.85);
            let width = natural_width * (1.0 - 0.51 * transfer);
            let rect =
                Rect::from_center_size(position, vec2(width, width / display.aspect_ratio()));
            let light = (64.0 + 191.0 * brightness[index]) as u8;
            draw_display(
                &painter,
                display.id(),
                rect,
                SCREENS[index],
                light,
                display_alpha,
            );
            if let Some(track) = track {
                let rail = ease(progress, 0.84, 0.95) * (1.0 - ease(progress, 0.952, 1.0));
                draw_track(&painter, track, rail, &palette);
            }
        }

        let language = crate::i18n::current(ctx);
        painter.text(
            viewport.left_top() + vec2(31.0, 17.0),
            Align2::LEFT_TOP,
            language.text("Brightness"),
            FontId::proportional(20.0),
            palette
                .text
                .gamma_multiply(1.0 - ease(progress, 0.74, 0.86)),
        );
        painter.text(
            pos2(viewport.center().x, viewport.bottom() - 13.0),
            Align2::CENTER_BOTTOM,
            language.text("Click or press any key to skip"),
            FontId::proportional(11.0),
            palette.text.gamma_multiply(fade),
        );
    }
}

fn draw_display(
    painter: &Painter,
    texture: egui::TextureId,
    bounds: Rect,
    screen: Rect,
    light: u8,
    alpha: f32,
) {
    let unchanged = Color32::WHITE.gamma_multiply(alpha);
    let lit_glass = Color32::from_gray(light).gamma_multiply(alpha);
    // Tessellate only once per pixel. The four surrounding strips keep the case and stand
    // at their photographed exposure, including when the whole display fades at the handoff.
    let patches = [
        (
            Rect::from_min_max(UV.min, pos2(UV.right(), screen.top())),
            unchanged,
        ),
        (
            Rect::from_min_max(pos2(UV.left(), screen.bottom()), UV.max),
            unchanged,
        ),
        (
            Rect::from_min_max(
                pos2(UV.left(), screen.top()),
                pos2(screen.left(), screen.bottom()),
            ),
            unchanged,
        ),
        (
            Rect::from_min_max(
                pos2(screen.right(), screen.top()),
                pos2(UV.right(), screen.bottom()),
            ),
            unchanged,
        ),
        (screen, lit_glass),
    ];
    let to_scene = |point: Pos2| bounds.min + bounds.size() * point.to_vec2();
    let mut mesh = Mesh::with_texture(texture);
    for (patch, color) in patches {
        mesh.add_rect_with_uv(
            Rect::from_min_max(to_scene(patch.min), to_scene(patch.max)),
            patch,
            color,
        );
    }
    painter.add(Shape::mesh(mesh));
}

fn draw_track(painter: &Painter, track: Track, alpha: f32, palette: &Palette) {
    if alpha == 0.0 {
        return;
    }
    let start = track.bounds.left_center();
    let end = track.bounds.right_center();
    let knob = start.lerp(end, track.level);
    painter.line_segment(
        [start, end],
        Stroke::new(4.0, palette.track.gamma_multiply(alpha)),
    );
    painter.line_segment(
        [start, knob],
        Stroke::new(4.0, palette.accent.gamma_multiply(alpha)),
    );
    painter.circle_filled(knob, 5.0, palette.text.gamma_multiply(alpha));
}

fn ease(progress: f32, start: f32, end: f32) -> f32 {
    let fraction = ((progress - start) / (end - start)).clamp(0.0, 1.0);
    fraction * fraction * (3.0 - 2.0 * fraction)
}

fn texture(ctx: &Context, name: &str, data: &[u8]) -> TextureHandle {
    let mut reader = png::Decoder::new(Cursor::new(data))
        .read_info()
        .expect("valid embedded splash layer");
    let mut pixels = vec![0; reader.output_buffer_size().expect("bounded splash layer")];
    let frame = reader
        .next_frame(&mut pixels)
        .expect("decodable embedded splash layer");
    let size = [frame.width as usize, frame.height as usize];
    let source = &pixels[..frame.buffer_size()];
    let image = match frame.color_type {
        png::ColorType::Rgb => egui::ColorImage::from_rgb(size, source),
        png::ColorType::Rgba => egui::ColorImage::from_rgba_unmultiplied(size, source),
        _ => unreachable!("RGB or RGBA splash layer"),
    };
    ctx.load_texture(name, image, TextureOptions::LINEAR)
}
