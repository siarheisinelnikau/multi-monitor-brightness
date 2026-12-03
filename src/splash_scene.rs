//! A single studio shot of two displays coming into alignment with the brightness controls.
use crate::theme::{Palette, Theme};
use egui::{
    Align2, Color32, Context, FontId, Id, LayerId, Mesh, Order, Painter, Pos2, Rect, Shape, Stroke,
    StrokeKind, TextureHandle, TextureOptions, Vec2, epaint::Vertex, pos2, vec2,
};
use std::io::Cursor;

const UV: Rect = Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0));

#[derive(Clone, Copy, Debug)]
pub struct Track {
    pub bounds: Rect,
    pub level: f32,
}

pub struct Artwork {
    room: TextureHandle,
    aperture: TextureHandle,
    open_aperture: TextureHandle,
}

impl Artwork {
    pub fn load(ctx: &Context) -> Self {
        Self {
            room: texture(
                ctx,
                "optics-studio",
                include_bytes!("../assets/splash-laboratory.png"),
            ),
            aperture: texture(
                ctx,
                "optics-aperture",
                include_bytes!("../assets/splash-aperture.png"),
            ),
            open_aperture: texture(
                ctx,
                "optics-aperture-open",
                include_bytes!("../assets/splash-aperture-open.png"),
            ),
        }
    }

    pub fn paint(&self, ctx: &Context, progress: f32, tracks: [Option<Track>; 2]) {
        let viewport = ctx.viewport_rect();
        let painter = ctx
            .layer_painter(LayerId::new(Order::Tooltip, Id::unique("launch-splash")))
            .with_clip_rect(viewport);
        let dark = ctx.theme() == egui::Theme::Dark;
        let palette = if dark { Theme::Dark } else { Theme::Light }.palette();

        let backdrop = 1.0 - ease(progress, 0.88, 0.997);
        painter.rect_filled(viewport, 0.0, palette.bg.gamma_multiply(backdrop));
        let room_tint = if dark {
            Color32::from_gray(134).gamma_multiply(backdrop)
        } else {
            Color32::from_rgb(230, 238, 255).gamma_multiply(0.35 * backdrop)
        };
        painter.image(
            self.room.id(),
            viewport.expand(15.0).translate(vec2(-5.0, 0.0)),
            UV,
            room_tint,
        );

        let shared_sweep = ease(progress, 0.48, 0.75) * 1.22 - 0.11;
        let aperture_open = ease(progress, 0.51, 0.72);
        let exposure = [
            0.21 + 0.65 * ease(progress, 0.04, 0.40) + 0.12 * ease(progress, 0.56, 0.73),
            0.17 + 0.60 * ease(progress, 0.24, 0.60) + 0.21 * ease(progress, 0.56, 0.73),
        ];
        let frame_alpha = 1.0 - ease(progress, 0.81, 0.907);
        for (index, (panel, uv)) in display_geometry(viewport, progress).into_iter().enumerate() {
            paint_panel(
                &painter,
                [self.aperture.id(), self.open_aperture.id()],
                panel,
                Surface {
                    uv,
                    exposure: exposure[index],
                    scan: shared_sweep,
                    aperture_open,
                    alpha: frame_alpha,
                },
            );
        }
        let reveal_tracks = ease(progress, 0.865, 0.918);
        let track_alpha = reveal_tracks * (1.0 - ease(progress, 0.959, 1.0));
        for track in tracks.into_iter().flatten() {
            paint_track(&painter, track, &palette, reveal_tracks, track_alpha);
        }

        painter.text(
            pos2(viewport.center().x, viewport.bottom() - 13.0),
            Align2::CENTER_BOTTOM,
            crate::i18n::current(ctx).text("Click or press any key to skip"),
            FontId::proportional(11.0),
            palette.text.gamma_multiply(0.72 * backdrop),
        );
    }
}

fn display_geometry(viewport: Rect, progress: f32) -> [(Rect, Rect); 2] {
    let width = (viewport.width() * 0.91)
        .min(viewport.height() * 1.38)
        .min(860.0);
    let center = pos2(
        viewport.center().x,
        viewport.top() + viewport.height() * 0.46,
    );
    [
        (
            vec2(-0.326, 0.0),
            vec2(0.34, 0.65),
            vec2(-0.035, -0.105),
            ease(progress, 0.04, 0.52),
        ),
        (
            vec2(0.186, 0.0),
            vec2(0.605, 0.367),
            vec2(0.037, 0.15),
            ease(progress, 0.14, 0.60),
        ),
    ]
    .map(|(position, size, offset, arrival)| {
        let motion = offset * (1.0 - arrival);
        let bounds = Rect::from_center_size(center + (position + motion) * width, size * width);
        (bounds, aperture_crop(position, size))
    })
}

fn aperture_crop(position: Vec2, size: Vec2) -> Rect {
    // Both UV rectangles come from one photographic field. The different screen heights
    // crop different parts of that field without scaling the aperture across the seam.
    let mid = pos2(0.50 + position.x * 0.91, 0.525 + position.y * 1.20);
    Rect::from_center_size(mid, size * vec2(0.91, 1.20))
}

struct Surface {
    uv: Rect,
    exposure: f32,
    scan: f32,
    aperture_open: f32,
    alpha: f32,
}

fn paint_panel(painter: &Painter, artwork: [egui::TextureId; 2], panel: Rect, surface: Surface) {
    if surface.alpha <= 0.0 {
        return;
    }
    let metal = |r, g, b| Color32::from_rgb(r, g, b).gamma_multiply(surface.alpha);
    let base_center = panel.center_bottom() + vec2(0.0, panel.height() * 0.20);
    let ledge = Rect::from_center_size(base_center, vec2(panel.width() * 0.48, 3.3));
    let stem = Rect::from_min_max(
        panel.center_bottom() - vec2(4.0, 1.0),
        base_center + vec2(4.0, 0.0),
    );
    painter.rect_filled(stem, 1.0, metal(41, 46, 52));
    painter.rect_filled(ledge, 1.0, metal(61, 65, 72));
    painter.hline(
        ledge.left() + 1.0..=ledge.right() - 1.0,
        ledge.top(),
        Stroke::new(0.65, metal(119, 124, 132)),
    );
    painter.rect_filled(panel.translate(vec2(1.8, 2.4)), 2.0, metal(20, 23, 28));
    painter.rect(
        panel,
        2.2,
        metal(12, 14, 17),
        Stroke::new(0.8, metal(76, 81, 92)),
        StrokeKind::Inside,
    );

    let glass = panel.shrink(2.0);
    painter.add(Shape::mesh(glass_mesh(artwork[0], glass, &surface, false)));
    if surface.aperture_open > 0.0 {
        painter.add(Shape::mesh(glass_mesh(artwork[1], glass, &surface, true)));
    }
}

fn glass_mesh(texture: egui::TextureId, glass: Rect, surface: &Surface, opening: bool) -> Mesh {
    // Sample one spatial exposure field across both pieces of glass.
    const ACROSS: u32 = 12;
    const DOWN: u32 = 8;
    let mut mesh = Mesh::with_texture(texture);
    for row in 0..=DOWN {
        let v = row as f32 / DOWN as f32;
        for column in 0..=ACROSS {
            let u = column as f32 / ACROSS as f32;
            let sample = pos2(
                egui::lerp(surface.uv.x_range(), u),
                egui::lerp(surface.uv.y_range(), v),
            );
            let distance = (sample.x - surface.scan + (sample.y - 0.5) * 0.12).abs();
            let streak = (1.0 - distance / 0.13).max(0.0);
            let light = (surface.exposure * (0.90 + 0.10 * u) + streak * 0.20).min(1.0);
            let alpha = if opening {
                // Keep the surrounding machined housing fixed when the blades open. Only
                // the optical center changes, including across the gap between the screens.
                let radius = ((sample - pos2(0.413, 0.51)) * vec2(1.52, 1.0)).length();
                let iris = surface.aperture_open * 0.52 - radius;
                surface.alpha * ease(iris, 0.0, 0.14)
            } else {
                surface.alpha
            };
            let tint = Color32::from_gray((255.0 * light) as u8).gamma_multiply(alpha);
            mesh.vertices.push(Vertex {
                pos: pos2(
                    egui::lerp(glass.x_range(), u),
                    egui::lerp(glass.y_range(), v),
                ),
                uv: sample,
                color: tint,
            });
        }
    }
    let stride = ACROSS + 1;
    for row in 0..DOWN {
        for column in 0..ACROSS {
            let top = row * stride + column;
            let bottom = top + stride;
            mesh.indices
                .extend([top, top + 1, bottom + 1, top, bottom + 1, bottom]);
        }
    }
    mesh
}

fn paint_track(painter: &Painter, track: Track, palette: &Palette, sweep: f32, alpha: f32) {
    if alpha <= 0.0 {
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
        [start, start.lerp(knob, sweep)],
        Stroke::new(4.0, palette.accent.gamma_multiply(alpha)),
    );
    painter.circle_filled(
        knob,
        5.0,
        palette.text.gamma_multiply(alpha * ease(sweep, 0.76, 1.0)),
    );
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn displays_keep_their_dimensions_as_they_slide_and_handoff() {
        let viewport = Rect::from_min_size(Pos2::ZERO, vec2(360.0, 510.0));
        let opening = display_geometry(viewport, 0.0);
        let aligned = display_geometry(viewport, 0.72);
        assert!(
            opening
                .iter()
                .zip(aligned)
                .all(|((first, _), (last, _))| first.center() != last.center())
        );
        for frame in 0..=20 {
            let time = frame as f32 / 20.0;
            for ((first, uv), (current, current_uv)) in
                opening.into_iter().zip(display_geometry(viewport, time))
            {
                assert!((first.size() - current.size()).length() < 0.01);
                assert_eq!(uv, current_uv);
            }
        }
    }
}
