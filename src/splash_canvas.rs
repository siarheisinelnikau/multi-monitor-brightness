//! Vertex-coloured meshes for the launch scene: shaded fills with feathered edges and soft glows.
//!
//! Shapes are described in their own coordinates. Colours are evaluated there, so a gradient
//! follows a part when it is placed in perspective, and positions are mapped to the screen by a
//! `place` function. Every outer edge gets a one-pixel feather, as egui's own tessellator does.
use egui::{Color32, Mesh, Pos2, Vec2, pos2, vec2};
use std::f32::consts::TAU;

pub type Stop = (f32, Color32);

/// Opaque palette mixing (and premultiplied interpolation for translucent colours).
pub fn mix(from: Color32, to: Color32, fraction: f32) -> Color32 {
    let t = fraction.clamp(0.0, 1.0);
    let [a0, a1, a2, a3] = from.to_array();
    let [b0, b1, b2, b3] = to.to_array();
    let lerp = |a: u8, b: u8| (f32::from(a) + (f32::from(b) - f32::from(a)) * t).round() as u8;
    Color32::from_rgba_premultiplied(lerp(a0, b0), lerp(a1, b1), lerp(a2, b2), lerp(a3, b3))
}

/// Premultiplied `src` over `dst`.
pub fn over(dst: Color32, src: Color32) -> Color32 {
    let keep = 255 - u16::from(src.a());
    let blend = |s: u8, d: u8| (u16::from(s) + (u16::from(d) * keep + 127) / 255).min(255) as u8;
    let [sr, sg, sb, sa] = src.to_array();
    let [dr, dg, db, da] = dst.to_array();
    Color32::from_rgba_premultiplied(blend(sr, dr), blend(sg, dg), blend(sb, db), blend(sa, da))
}

pub fn alpha(color: Color32, opacity: f32) -> Color32 {
    color.gamma_multiply(opacity.clamp(0.0, 1.0))
}

/// Multiplies a colour by the accent, keeping the bevels of the steel under the tint.
pub fn charged(color: Color32, accent: Color32) -> Color32 {
    let [r, g, b, a] = color.to_array();
    let [ar, ag, ab, _] = accent.to_array();
    let multiply = |c: u8, k: u8| ((u16::from(c) * u16::from(k) + 127) / 255) as u8;
    Color32::from_rgba_premultiplied(multiply(r, ar), multiply(g, ag), multiply(b, ab), a)
}

pub fn sample(stops: &[Stop], position: f32) -> Color32 {
    let Some(first) = stops.first() else {
        return Color32::TRANSPARENT;
    };
    if position <= first.0 {
        return first.1;
    }
    for pair in stops.windows(2) {
        let ((from, a), (to, b)) = (pair[0], pair[1]);
        if position <= to {
            return mix(a, b, (position - from) / (to - from).max(1e-6));
        }
    }
    stops[stops.len() - 1].1
}

/// A linear gradient from `from` to `to`, clamped at both ends.
pub fn linear<const N: usize>(from: Pos2, to: Pos2, stops: [Stop; N]) -> impl Fn(Pos2) -> Color32 {
    let axis = to - from;
    let length = axis.length_sq().max(1e-6);
    move |point| sample(&stops, (point - from).dot(axis) / length)
}

/// An elliptical radial gradient around `center`.
pub fn radial<const N: usize>(
    center: Pos2,
    radius: Vec2,
    stops: [Stop; N],
) -> impl Fn(Pos2) -> Color32 {
    move |point| sample(&stops, ((point - center) / radius).length())
}

/// A rounded rectangle as a closed contour, clockwise on screen, with long edges subdivided so
/// that gradients are sampled finely enough along them.
pub fn rounded_rect(min: Pos2, max: Pos2, radius: f32, step: f32) -> Vec<Pos2> {
    let radius = radius
        .min((max.x - min.x) * 0.5)
        .min((max.y - min.y) * 0.5)
        .max(0.0);
    let corners = [
        (pos2(max.x - radius, min.y + radius), -0.25),
        (pos2(max.x - radius, max.y - radius), 0.0),
        (pos2(min.x + radius, max.y - radius), 0.25),
        (pos2(min.x + radius, min.y + radius), 0.5),
    ];
    let arc = if radius > 0.0 { 5 } else { 0 };
    let mut points = Vec::new();
    for (index, (center, turn)) in corners.iter().enumerate() {
        for k in 0..=arc {
            let angle = (turn + 0.25 * k as f32 / arc.max(1) as f32) * TAU;
            points.push(*center + radius * vec2(angle.cos(), angle.sin()));
            if radius == 0.0 {
                break;
            }
        }
        let (next, _) = corners[(index + 1) % 4];
        let start = *points.last().unwrap();
        let end = next
            + radius * {
                let angle = corners[(index + 1) % 4].1 * TAU;
                vec2(angle.cos(), angle.sin())
            };
        let pieces = ((end - start).length() / step).ceil().max(1.0) as usize;
        for k in 1..pieces {
            points.push(start + (end - start) * (k as f32 / pieces as f32));
        }
    }
    points
}

/// A closed ellipse contour.
pub fn ellipse(center: Pos2, radius: Vec2, segments: usize) -> Vec<Pos2> {
    (0..segments)
        .map(|k| {
            let angle = k as f32 / segments as f32 * TAU;
            center + vec2(angle.cos() * radius.x, angle.sin() * radius.y)
        })
        .collect()
}

/// A bar from `from` to `to` with round ends; the width tapers from `start` to `end`.
pub fn capsule(from: Pos2, to: Pos2, start: f32, end: f32) -> Vec<Pos2> {
    let axis = (to - from).normalized();
    let side = vec2(-axis.y, axis.x);
    // Thin bars need few points on their round ends.
    let steps = if start.max(end) < 2.5 { 3 } else { 6 };
    let mut points = Vec::new();
    for k in 0..=steps {
        let angle = k as f32 / steps as f32 * TAU * 0.5;
        points.push(to + (side * angle.cos() + axis * angle.sin()) * end * 0.5);
    }
    for k in 0..=steps {
        let angle = k as f32 / steps as f32 * TAU * 0.5;
        points.push(from - (side * angle.cos() + axis * angle.sin()) * start * 0.5);
    }
    points
}

pub struct Canvas {
    pub mesh: Mesh,
    /// One physical pixel in points.
    pixel: f32,
}

impl Canvas {
    pub fn new(pixels_per_point: f32) -> Self {
        Self {
            mesh: Mesh::default(),
            pixel: 1.0 / pixels_per_point.max(0.1),
        }
    }

    fn vertex(&mut self, position: Pos2, color: Color32) -> u32 {
        let index = self.mesh.vertices.len() as u32;
        self.mesh.colored_vertex(position, color);
        index
    }

    fn quad(&mut self, a: u32, b: u32, c: u32, d: u32) {
        self.mesh.add_triangle(a, b, c);
        self.mesh.add_triangle(a, c, d);
    }

    /// Fills the inside of `contour` (convex, or star-shaped around its centre). Colours come
    /// from `paint` in shape coordinates; rings of samples get denser toward the edge, where
    /// bevels and stripes are narrow.
    pub fn fill(
        &mut self,
        contour: &[Pos2],
        place: &impl Fn(Pos2) -> Pos2,
        paint: &impl Fn(Pos2) -> Color32,
    ) {
        self.fill_rings(contour, place, paint, &[0.45, 0.8, 1.0]);
    }

    /// Like [`Self::fill`] for a single color, or paint that is sampled well enough on the edge.
    pub fn fill_flat(
        &mut self,
        contour: &[Pos2],
        place: &impl Fn(Pos2) -> Pos2,
        paint: &impl Fn(Pos2) -> Color32,
    ) {
        self.fill_rings(contour, place, paint, &[1.0]);
    }

    fn fill_rings(
        &mut self,
        contour: &[Pos2],
        place: &impl Fn(Pos2) -> Pos2,
        paint: &impl Fn(Pos2) -> Color32,
        rings: &[f32],
    ) {
        let count = contour.len();
        if count < 3 {
            return;
        }
        let center = (contour
            .iter()
            .fold(Vec2::ZERO, |sum, point| sum + point.to_vec2())
            / count as f32)
            .to_pos2();
        let screen: Vec<_> = contour.iter().map(|point| place(*point)).collect();
        let normals = outward_normals(&screen);
        let middle = self.vertex(place(center), paint(center));
        let first = self.mesh.vertices.len() as u32;
        for (ring, share) in rings.iter().enumerate() {
            for index in 0..count {
                let local = center + (contour[index] - center) * *share;
                let position = if ring + 1 == rings.len() {
                    screen[index] - normals[index] * (0.5 * self.pixel)
                } else {
                    place(local)
                };
                self.vertex(position, paint(local));
            }
        }
        for index in 0..count {
            self.vertex(
                screen[index] + normals[index] * (0.5 * self.pixel),
                Color32::TRANSPARENT,
            );
        }
        let at = |ring: usize, index: usize| first + (ring * count + index % count) as u32;
        for index in 0..count {
            self.mesh
                .add_triangle(middle, at(0, index), at(0, index + 1));
        }
        for ring in 0..rings.len() {
            for index in 0..count {
                self.quad(
                    at(ring, index),
                    at(ring, index + 1),
                    at(ring + 1, index + 1),
                    at(ring + 1, index),
                );
            }
        }
    }

    /// Fills the band between two contours with the same number of points, such as the bezel
    /// around a screen. Only the outer edge is feathered: the inner part is covered later.
    pub fn band(
        &mut self,
        outer: &[Pos2],
        inner: &[Pos2],
        place: &impl Fn(Pos2) -> Pos2,
        paint: &impl Fn(Pos2) -> Color32,
    ) {
        let count = outer.len();
        if count < 3 || inner.len() != count {
            return;
        }
        let screen: Vec<_> = outer.iter().map(|point| place(*point)).collect();
        let normals = outward_normals(&screen);
        let first = self.mesh.vertices.len() as u32;
        for index in 0..count {
            self.vertex(
                screen[index] + normals[index] * (0.5 * self.pixel),
                Color32::TRANSPARENT,
            );
        }
        for index in 0..count {
            self.vertex(
                screen[index] - normals[index] * (0.5 * self.pixel),
                paint(outer[index]),
            );
        }
        for share in [0.5, 1.0] {
            for index in 0..count {
                let local = outer[index] + (inner[index] - outer[index]) * share;
                self.vertex(place(local), paint(local));
            }
        }
        let at = |ring: usize, index: usize| first + (ring * count + index % count) as u32;
        for ring in 0..3 {
            for index in 0..count {
                self.quad(
                    at(ring, index),
                    at(ring, index + 1),
                    at(ring + 1, index + 1),
                    at(ring + 1, index),
                );
            }
        }
    }

    /// A thin closed line along `contour`, antialiased on both sides.
    pub fn outline(
        &mut self,
        contour: &[Pos2],
        place: &impl Fn(Pos2) -> Pos2,
        width: f32,
        color: Color32,
    ) {
        let count = contour.len();
        if count < 3 || color.a() == 0 {
            return;
        }
        let screen: Vec<_> = contour.iter().map(|point| place(*point)).collect();
        let normals = outward_normals(&screen);
        // Lines thinner than a pixel fade instead of thinning, as egui's own strokes do.
        let (core, color) = if width < self.pixel {
            (0.0, alpha(color, width / self.pixel))
        } else {
            (width - self.pixel, color)
        };
        // A line up to a pixel wide is a single ridge; a wider one has a solid core.
        let rings: &[(f32, Color32)] = if core <= 0.0 {
            &[
                (self.pixel, Color32::TRANSPARENT),
                (0.0, color),
                (-self.pixel, Color32::TRANSPARENT),
            ]
        } else {
            &[
                (0.5 * core + self.pixel, Color32::TRANSPARENT),
                (0.5 * core, color),
                (-0.5 * core, color),
                (-0.5 * core - self.pixel, Color32::TRANSPARENT),
            ]
        };
        let first = self.mesh.vertices.len() as u32;
        for (offset, shade) in rings {
            for index in 0..count {
                self.vertex(screen[index] + normals[index] * *offset, *shade);
            }
        }
        let at = |ring: usize, index: usize| first + (ring * count + index % count) as u32;
        for ring in 0..rings.len() - 1 {
            for index in 0..count {
                self.quad(
                    at(ring, index),
                    at(ring, index + 1),
                    at(ring + 1, index + 1),
                    at(ring + 1, index),
                );
            }
        }
    }

    /// An opaque rectangle shaded per vertex on a grid of about `cell` points, for soft lights
    /// that would otherwise be blended over each other across the whole window.
    pub fn shade_rect(&mut self, rect: egui::Rect, cell: f32, color: &impl Fn(Pos2) -> Color32) {
        let columns = (rect.width() / cell).ceil().max(1.0) as u32;
        let rows = (rect.height() / cell).ceil().max(1.0) as u32;
        let first = self.mesh.vertices.len() as u32;
        for row in 0..=rows {
            for column in 0..=columns {
                let point = rect.lerp_inside(vec2(
                    column as f32 / columns as f32,
                    row as f32 / rows as f32,
                ));
                self.vertex(point, color(point));
            }
        }
        let at = |row: u32, column: u32| first + row * (columns + 1) + column;
        for row in 0..rows {
            for column in 0..columns {
                self.quad(
                    at(row, column),
                    at(row, column + 1),
                    at(row + 1, column + 1),
                    at(row + 1, column),
                );
            }
        }
    }

    /// A soft radial light in screen coordinates; `stops` run from the center to the rim.
    pub fn glow(&mut self, center: Pos2, radius: Vec2, stops: &[Stop]) {
        if stops.is_empty() || radius.x <= 0.0 || radius.y <= 0.0 {
            return;
        }
        // Soft edges hide the polygon; small lights need few segments.
        let segments = (radius.max_elem() * 0.5).clamp(16.0, 64.0) as usize;
        let middle = self.vertex(center, sample(stops, 0.0));
        let rings: Vec<f32> = stops
            .iter()
            .map(|(position, _)| *position)
            .filter(|position| *position > 0.0)
            .collect();
        let first = self.mesh.vertices.len() as u32;
        for position in &rings {
            let color = sample(stops, *position);
            for index in 0..segments {
                let angle = index as f32 / segments as f32 * TAU;
                self.vertex(
                    center + vec2(angle.cos() * radius.x, angle.sin() * radius.y) * *position,
                    color,
                );
            }
        }
        let at = |ring: usize, index: usize| first + (ring * segments + index % segments) as u32;
        if rings.is_empty() {
            return;
        }
        for index in 0..segments {
            self.mesh
                .add_triangle(middle, at(0, index), at(0, index + 1));
        }
        for ring in 0..rings.len() - 1 {
            for index in 0..segments {
                self.quad(
                    at(ring, index),
                    at(ring, index + 1),
                    at(ring + 1, index + 1),
                    at(ring + 1, index),
                );
            }
        }
    }

    /// The backdrop, shaded by `color`, everywhere in `area` except a round opening of `radius`
    /// around `center`, whose edge fades over the outer `1 - clear` share of the radius.
    pub fn around_opening(
        &mut self,
        area: egui::Rect,
        center: Pos2,
        radius: f32,
        clear: f32,
        color: &impl Fn(Pos2) -> Color32,
    ) {
        const SEGMENTS: usize = 80;
        const STEP: f32 = 56.0;
        // Rings out to every corner of the area; the clip rectangle trims the rest.
        let reach = [
            area.left_top(),
            area.right_top(),
            area.left_bottom(),
            area.right_bottom(),
        ]
        .iter()
        .map(|corner| corner.distance(center))
        .fold(0.0, f32::max)
            + 2.0;
        let mut rings = vec![radius * clear, radius];
        let mut distance = radius;
        while distance < reach {
            distance = (distance + STEP).min(reach);
            rings.push(distance);
        }
        let first = self.mesh.vertices.len() as u32;
        for (ring, distance) in rings.iter().enumerate() {
            for index in 0..SEGMENTS {
                let angle = index as f32 / SEGMENTS as f32 * TAU;
                let point = center + *distance * vec2(angle.cos(), angle.sin());
                let shade = if ring == 0 {
                    Color32::TRANSPARENT
                } else {
                    color(point)
                };
                self.vertex(point, shade);
            }
        }
        let at = |ring: usize, index: usize| first + (ring * SEGMENTS + index % SEGMENTS) as u32;
        for ring in 0..rings.len() - 1 {
            for index in 0..SEGMENTS {
                self.quad(
                    at(ring, index),
                    at(ring, index + 1),
                    at(ring + 1, index + 1),
                    at(ring + 1, index),
                );
            }
        }
    }
}

/// Unit outward normals at each vertex of a closed screen contour, mitered so that offset edges
/// stay parallel to the originals.
fn outward_normals(points: &[Pos2]) -> Vec<Vec2> {
    let count = points.len();
    let area: f32 = (0..count)
        .map(|index| {
            let (a, b) = (points[index], points[(index + 1) % count]);
            a.x * b.y - b.x * a.y
        })
        .sum();
    let sign = if area >= 0.0 { 1.0 } else { -1.0 };
    let edge_normal = |from: Pos2, to: Pos2| {
        let edge = to - from;
        let length = edge.length();
        (length > 1e-5).then(|| vec2(edge.y, -edge.x) * (sign / length))
    };
    (0..count)
        .map(|index| {
            let previous = points[(index + count - 1) % count];
            let current = points[index];
            let next = points[(index + 1) % count];
            match (edge_normal(previous, current), edge_normal(current, next)) {
                (Some(a), Some(b)) => {
                    let sum = a + b;
                    let length = sum.length();
                    if length < 1e-4 {
                        b
                    } else {
                        let normal = sum / length;
                        normal / normal.dot(b).max(0.5)
                    }
                }
                (Some(a), None) => a,
                (None, Some(b)) => b,
                (None, None) => Vec2::ZERO,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gradients_interpolate_between_stops_and_clamp_at_the_ends() {
        let stops = [(0.0, Color32::BLACK), (1.0, Color32::WHITE)];
        assert_eq!(sample(&stops, -1.0), Color32::BLACK);
        assert_eq!(sample(&stops, 2.0), Color32::WHITE);
        assert_eq!(sample(&stops, 0.5), Color32::from_gray(128));
        let ramp = linear(pos2(0.0, 0.0), pos2(10.0, 0.0), stops);
        assert_eq!(ramp(pos2(5.0, 40.0)), Color32::from_gray(128));
        assert_eq!(
            charged(Color32::WHITE, Color32::from_rgb(10, 20, 30)),
            Color32::from_rgb(10, 20, 30)
        );
    }

    #[test]
    fn fills_feather_outward_whatever_the_winding() {
        for contour in [
            rounded_rect(pos2(0.0, 0.0), pos2(40.0, 20.0), 4.0, 6.0),
            rounded_rect(pos2(0.0, 0.0), pos2(40.0, 20.0), 4.0, 6.0)
                .into_iter()
                .rev()
                .collect(),
        ] {
            let mut canvas = Canvas::new(2.0);
            canvas.fill(&contour, &|point| point, &|_| Color32::WHITE);
            let bounds = canvas.mesh.calc_bounds();
            assert!((bounds.min.x - -0.25).abs() < 0.01 && (bounds.max.y - 20.25).abs() < 0.01);
            assert!(canvas.mesh.is_valid());
        }
    }
}
