//! Three steel monitors under a rising sun, drawn procedurally for the launch scene.
//!
//! The monitors settle in, a steel sun rises behind the middle one and its rays spring out one
//! by one. A brightness slider under the name fills while the screens light up from left to
//! right, from dark glass to one picture spread over all three. When the slider is full the steel
//! takes the accent, the sun flares and two rings leave it; then the mark flies past the viewer
//! while an iris opens from the sun onto the real controls.
use crate::{
    splash_canvas::{
        Canvas, Stop, alpha, capsule, charged, ellipse, linear, mix, over, radial, rounded_rect,
        sample,
    },
    theme::Theme,
};
use egui::{Align2, Color32, Context, FontId, Id, LayerId, Order, Pos2, Rect, Shape, pos2, vec2};

/// The whole intro, in milliseconds after its first presented frame.
pub const END: f32 = 1730.0;
/// A click or a key runs the ending over this time.
pub const DISMISS: f32 = 340.0;

const OPEN_START: f32 = 1390.0;
const EXIT_START: f32 = 1330.0;
const EXIT_END: f32 = 1650.0;
const TEXT_FADE_START: f32 = 1220.0;
const TEXT_FADE_END: f32 = 1380.0;
const BODY_START: f32 = 0.0;
const BODY_VISIBLE: f32 = 200.0;
const BODY_SETTLED: f32 = 340.0;
const SIDE_STARTS: [f32; 2] = [110.0, 160.0];
const SIDE_OPEN: f32 = 400.0;
const SIDE_VISIBLE: f32 = 180.0;
const SUN_START: f32 = 260.0;
const SUN_RISEN: f32 = 640.0;
const RAY_START: f32 = 450.0;
const RAY_STAGGER: f32 = 34.0;
const RAY_OPEN: f32 = 330.0;
const TITLE_START: f32 = 300.0;
const TITLE_VISIBLE: f32 = 560.0;
const TRACK_START: f32 = 360.0;
const TRACK_DRAWN: f32 = 600.0;
const KNOB_START: f32 = 460.0;
const KNOB_END: f32 = 900.0;
const CAPTION_START: f32 = 500.0;
const CAPTION_VISIBLE: f32 = 760.0;
const GLINT_START: f32 = 380.0;
const GLINT_END: f32 = 1080.0;
const CHARGE_START: f32 = 760.0;
const CHARGE_FULL: f32 = 880.0;
const CHARGE_FADE: f32 = 960.0;
const CHARGE_END: f32 = 1140.0;
/// Each part charges this much later than the one nearer to the sun.
const CHARGE_STAGGER: f32 = 30.0;
const PULSES: [(f32, f32); 2] = [(780.0, 1.0), (900.0, 0.7)];
const PULSE_LENGTH: f32 = 420.0;

/// The share of the iris that is clear; the rest is its soft edge.
const IRIS_CLEAR: f32 = 0.68;
/// How much the mark grows as it flies past the viewer.
const FLIGHT: f32 = 0.32;
/// How far the controls stand back while the iris opens, as a share of their size.
const CONTENT_DEPTH: f32 = 0.08;
const CHARGE_DEPTH: f32 = 0.82;
/// How bright the screens stay once they are on; the charge lights them fully for a moment.
const SCREEN_ON: f32 = 0.76;
/// Where the slider starts, as a share of its length.
const KNOB_FROM: f32 = 0.04;

// The mark in its own units: 300 wide around x = 0 and 162 tall.
const MARK_HALF_WIDTH: f32 = 150.0;
const MARK_HEIGHT: f32 = 162.0;
const SUN: Pos2 = pos2(0.0, 36.0);
const SUN_RADIUS: f32 = 14.5;
/// The sun waits behind the middle screen before it rises.
const SUN_HIDDEN: f32 = 106.0;
const RAY_INNER: f32 = 20.5;
const RAY_LENGTH: f32 = 10.5;
const RAYS: usize = 7;
const SIDE_OFFSET: f32 = 101.0;
const SIDE_CENTER_Y: f32 = 106.0;
/// Each side screen turns toward the viewer: its outer edge is this much taller than its inner.
const SIDE_TURN: f32 = 0.13;
const SIDE_NARROWING: f32 = 0.92;

const TITLE_SIZE: f32 = 23.0;
const CAPTION_SIZE: f32 = 14.0;
const TITLE_HEIGHT: f32 = 30.0;
const CAPTION_HEIGHT: f32 = 18.0;
const TITLE_GAP: f32 = 16.0;
const RULE_GAP: f32 = 21.0;
const CAPTION_GAP: f32 = 17.0;
const RULE_HALF: f32 = 96.0;
const GLYPH_OFFSET: f32 = 19.0;

const WHITE: Color32 = Color32::WHITE;
const BLACK: Color32 = Color32::BLACK;
const WARM: Color32 = Color32::from_rgb(0xe1, 0xc9, 0x92);

const STANDARD: Curve = Curve(0.4, 0.0, 0.2, 1.0);
const DECELERATE: Curve = Curve(0.0, 0.0, 0.2, 1.0);
const ACCELERATE: Curve = Curve(0.4, 0.0, 1.0, 1.0);
const SPRING: Curve = Curve(0.22, 1.18, 0.36, 1.0);
const BACK: Curve = Curve(0.34, 1.56, 0.64, 1.0);

/// A cubic Bézier timing curve from (0, 0) to (1, 1), as in CSS.
#[derive(Clone, Copy)]
struct Curve(f32, f32, f32, f32);

impl Curve {
    fn at(self, x: f32) -> f32 {
        if x <= 0.0 || x >= 1.0 {
            return x.clamp(0.0, 1.0);
        }
        let value = |t: f32, p: f32, q: f32| {
            let u = 1.0 - t;
            3.0 * u * u * t * p + 3.0 * u * t * t * q + t * t * t
        };
        let (mut low, mut high) = (0.0, 1.0);
        for _ in 0..18 {
            let middle = (low + high) * 0.5;
            if value(middle, self.0, self.2) < x {
                low = middle;
            } else {
                high = middle;
            }
        }
        value((low + high) * 0.5, self.1, self.3)
    }
}

fn span(t: f32, from: f32, to: f32) -> f32 {
    ((t - from) / (to - from)).clamp(0.0, 1.0)
}

fn ease(t: f32, from: f32, to: f32) -> f32 {
    STANDARD.at(span(t, from, to))
}

fn charge(t: f32) -> f32 {
    ease(t, CHARGE_START, CHARGE_FULL) * (1.0 - ease(t, CHARGE_FADE, CHARGE_END))
}

/// A quick rise and a slower fall over 0..1, for a beat.
fn bump(x: f32) -> f32 {
    if x <= 0.0 || x >= 1.0 {
        0.0
    } else if x < 0.3 {
        STANDARD.at(x / 0.3)
    } else {
        ((1.0 - x) / 0.7).powi(2)
    }
}

/// The slider's position as a share of its length. It springs past the full end a little and
/// settles back, like a knob let go against its stop.
fn level(t: f32) -> f32 {
    let travel = BACK.at(span(t, KNOB_START, KNOB_END));
    let travel = if travel > 1.0 {
        1.0 + (travel - 1.0) * 0.3
    } else {
        travel
    };
    KNOB_FROM + (1.0 - KNOB_FROM) * travel
}

/// A point of the scene's timeline. `dismissed` runs the ending from 0 to 1 after a click.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Moment {
    pub millis: f32,
    pub dismissed: f32,
}

impl Moment {
    pub const START: Self = Self {
        millis: 0.0,
        dismissed: 0.0,
    };

    pub fn finished(self) -> bool {
        self.millis >= END || self.dismissed >= 1.0
    }

    fn open(self) -> f32 {
        span(self.millis, OPEN_START, END).max(self.dismissed)
    }

    fn leave(self) -> f32 {
        span(self.millis, EXIT_START, EXIT_END).max(self.dismissed)
    }

    fn text(self) -> f32 {
        1.0 - ease(self.millis, TEXT_FADE_START, TEXT_FADE_END)
            .max(STANDARD.at((self.dismissed * 1.8).min(1.0)))
    }

    /// Whether the controls are covered and need not be laid out yet. They are built again a
    /// little before the iris, so that their first layout passes are behind the backdrop.
    pub fn controls_hidden(self) -> bool {
        self.dismissed == 0.0 && self.millis < OPEN_START - 150.0
    }

    /// The scale of the controls while the iris reveals them, or `None` while they are covered.
    pub fn content_scale(self) -> Option<f32> {
        let open = self.open();
        (open > 0.0).then(|| 1.0 - CONTENT_DEPTH * (1.0 - DECELERATE.at(open)))
    }
}

/// Where the scene sits in a window of any size.
#[derive(Clone, Copy, Debug)]
pub struct Layout {
    viewport: Rect,
    scale: f32,
    origin: Pos2,
    title_top: f32,
    rule_y: f32,
    caption_top: f32,
}

impl Layout {
    pub fn new(viewport: Rect) -> Self {
        let text = TITLE_GAP + TITLE_HEIGHT + RULE_GAP + CAPTION_GAP + CAPTION_HEIGHT;
        let scale = ((viewport.width() - 72.0) / (2.0 * MARK_HALF_WIDTH))
            .min((viewport.height() - 56.0 - text) / MARK_HEIGHT)
            .clamp(0.45, 1.0);
        let block = MARK_HEIGHT * scale + text;
        let top = viewport.top() + ((viewport.height() - block) * 0.5).max(0.0);
        let title_top = top + MARK_HEIGHT * scale + TITLE_GAP;
        let rule_y = title_top + TITLE_HEIGHT + RULE_GAP;
        Self {
            viewport,
            scale,
            origin: pos2(viewport.center().x, top),
            title_top,
            rule_y,
            caption_top: rule_y + CAPTION_GAP,
        }
    }

    fn mark(&self, point: Pos2) -> Pos2 {
        self.origin + point.to_vec2() * self.scale
    }

    /// The sun's resting place on screen: the focus of the pulses, the flight and the iris.
    pub fn focus(&self) -> Pos2 {
        self.mark(SUN)
    }

    fn reach(&self) -> f32 {
        let focus = self.focus();
        [
            self.viewport.left_top(),
            self.viewport.right_top(),
            self.viewport.left_bottom(),
            self.viewport.right_bottom(),
        ]
        .iter()
        .map(|corner| corner.distance(focus))
        .fold(1.0, f32::max)
    }

    #[cfg(test)]
    fn bounds(&self) -> Rect {
        Rect::from_min_max(
            self.mark(pos2(-MARK_HALF_WIDTH, 0.0)),
            pos2(
                self.mark(pos2(MARK_HALF_WIDTH, 0.0)).x,
                self.caption_top + CAPTION_HEIGHT,
            ),
        )
    }
}

/// A soft radial light.
struct Light {
    center: Pos2,
    radius: egui::Vec2,
    stops: [Stop; 3],
}

impl Light {
    fn at(&self, point: Pos2) -> Color32 {
        sample(&self.stops, ((point - self.center) / self.radius).length())
    }
}

/// Three tones of steel mixed from the palette.
struct Metal {
    dark: Color32,
    body: Color32,
    light: Color32,
}

impl Metal {
    fn tone(&self, level: f32) -> Color32 {
        if level < 0.5 {
            mix(self.dark, self.body, level * 2.0)
        } else {
            mix(self.body, self.light, (level - 0.5) * 2.0)
        }
    }
}

struct Look {
    backdrop: Color32,
    text: Color32,
    muted: Color32,
    accent: Color32,
    track: Color32,
    metal: Metal,
    glass: [Color32; 3],
    shadow: f32,
    /// How much of the accent the halo mixes into the backdrop, at its core and half way out.
    halo: (f32, f32),
    /// The picture on the lit screens, from its bright core outward.
    picture: [Stop; 4],
}

impl Look {
    fn new(theme: Theme) -> Self {
        let p = theme.palette();
        if theme == Theme::Light {
            Self {
                backdrop: p.bg,
                text: p.text,
                muted: p.muted,
                accent: p.accent,
                track: p.track,
                metal: Metal {
                    dark: mix(p.text, p.accent, 0.25),
                    body: mix(p.muted, p.accent, 0.30),
                    light: mix(p.accent, p.bg, 0.48),
                },
                glass: [
                    mix(p.text, p.accent, 0.30),
                    mix(p.text, p.accent, 0.12),
                    mix(p.text, BLACK, 0.30),
                ],
                shadow: 0.22,
                halo: (0.14, 0.06),
                picture: [
                    (0.0, mix(p.accent, WHITE, 0.86)),
                    (0.24, mix(p.accent, WHITE, 0.52)),
                    (0.58, mix(p.accent, WHITE, 0.16)),
                    (1.0, p.accent),
                ],
            }
        } else {
            let steel = mix(p.muted, p.border, 0.30);
            Self {
                backdrop: p.bg,
                text: p.text,
                muted: p.muted,
                accent: p.accent,
                track: p.track,
                metal: Metal {
                    dark: mix(mix(steel, p.bg, 0.78), p.accent, 0.12),
                    body: mix(steel, p.bg, 0.32),
                    light: mix(steel, WHITE, 0.86),
                },
                glass: [
                    mix(p.bg, steel, 0.16),
                    mix(p.bg, steel, 0.07),
                    mix(p.bg, BLACK, 0.40),
                ],
                shadow: 0.65,
                halo: (0.30, 0.13),
                picture: [
                    (0.0, mix(p.accent, WHITE, 0.72)),
                    (0.24, mix(p.accent, WHITE, 0.26)),
                    (0.58, p.accent),
                    (1.0, mix(p.accent, BLACK, 0.50)),
                ],
            }
        }
    }
}

/// One diagonal stripe of light that sweeps across all the steel.
#[derive(Clone, Copy)]
struct Glint {
    center: Pos2,
    shine: Color32,
}

impl Glint {
    const AXIS: egui::Vec2 = vec2(0.870, -0.493);
    const HALF_WIDTH: f32 = 22.0;

    fn at(t: f32, accent: Color32) -> Option<Self> {
        (GLINT_START..=GLINT_END).contains(&t).then(|| Self {
            center: pos2(-235.0 + 480.0 * span(t, GLINT_START, GLINT_END), 90.0),
            shine: mix(WHITE, accent, 0.10),
        })
    }

    /// Whether the stripe touches a part at all, so that parts it misses cost nothing.
    fn crosses(self, contour: &[Pos2], to_mark: &impl Fn(Pos2) -> Pos2) -> bool {
        let (low, high) = contour
            .iter()
            .fold((f32::MAX, f32::MIN), |(low, high), point| {
                let along = (to_mark(*point) - self.center).dot(Self::AXIS);
                (low.min(along), high.max(along))
            });
        low < Self::HALF_WIDTH && high > -Self::HALF_WIDTH
    }

    fn color(self, point: Pos2, opacity: f32) -> Color32 {
        let distance = (point - self.center).dot(Self::AXIS).abs() / Self::HALF_WIDTH;
        alpha(self.shine, opacity * (1.0 - distance).max(0.0))
    }
}

/// Steel levels along a line, 0 the deepest shadow and 1 the brightest edge.
fn levels<const N: usize>(from: Pos2, to: Pos2, stops: [(f32, f32); N]) -> impl Fn(Pos2) -> f32 {
    let axis = to - from;
    let length = axis.length_sq().max(1e-6);
    move |point| {
        let position = (point - from).dot(axis) / length;
        let Some(first) = stops.first() else {
            return 0.5;
        };
        if position <= first.0 {
            return first.1;
        }
        for pair in stops.windows(2) {
            let ((a, x), (b, y)) = (pair[0], pair[1]);
            if position <= b {
                return x + (y - x) * (position - a) / (b - a).max(1e-6);
            }
        }
        stops[N - 1].1
    }
}

/// A monitor in its own units, centered on its screen.
struct Monitor {
    half: egui::Vec2,
    radius: f32,
    /// Bezel widths at the sides and top, and at the bottom.
    bezel: (f32, f32),
    neck: (f32, f32),
    foot: (f32, f32, f32),
}

const MIDDLE: Monitor = Monitor {
    half: vec2(64.0, 41.0),
    radius: 5.0,
    bezel: (3.4, 6.2),
    neck: (5.0, 53.0),
    foot: (24.0, 52.5, 57.0),
};

const SIDE: Monitor = Monitor {
    half: vec2(43.0, 28.0),
    radius: 4.0,
    bezel: (2.8, 5.0),
    neck: (3.8, 39.5),
    foot: (17.0, 39.0, 42.5),
};

struct Scene<'a> {
    t: f32,
    look: &'a Look,
    layout: Layout,
    flight: f32,
    /// The mark swells for a beat when the slider is full.
    thump: f32,
    out: f32,
    glint: Option<Glint>,
    /// How far the slider has filled, 0..1 with a little spring past 1.
    lit: f32,
    picture: [Stop; 4],
    /// How bright the lit screens are: steady once on, full for a moment at the charge.
    screen: f32,
}

impl Scene<'_> {
    /// Mark units to the screen, including the flight past the viewer.
    fn place(&self, point: Pos2) -> Pos2 {
        let focus = self.layout.focus();
        focus + (self.layout.mark(point) - focus) * (self.flight * self.thump)
    }

    fn fly(&self, point: Pos2) -> Pos2 {
        let focus = self.layout.focus();
        focus + (point - focus) * self.flight
    }

    /// One steel part: its bevels, the accent charge over them and the glint.
    fn steel(
        &self,
        canvas: &mut Canvas,
        contour: &[Pos2],
        to_mark: &impl Fn(Pos2) -> Pos2,
        shade: &impl Fn(Pos2) -> f32,
        opacity: f32,
        charge: f32,
    ) {
        if opacity <= 0.0 {
            return;
        }
        let place = |point| self.place(to_mark(point));
        let glint = self.glint.filter(|glint| glint.crosses(contour, to_mark));
        canvas.fill(contour, &place, &|point| {
            self.steel_color(shade(point), to_mark(point), opacity, charge, glint)
        });
    }

    /// The steel's bevel, the accent charge over it and the glint over both, composed per point
    /// so that each part is one layer for the CPU renderer.
    fn steel_color(
        &self,
        level: f32,
        point: Pos2,
        opacity: f32,
        charge: f32,
        glint: Option<Glint>,
    ) -> Color32 {
        let tone = self.look.metal.tone(level);
        let mut color = alpha(tone, opacity);
        if charge > 0.0 {
            color = over(
                color,
                alpha(
                    charged(tone, self.look.accent),
                    opacity * charge * CHARGE_DEPTH,
                ),
            );
        }
        if let Some(glint) = glint {
            color = over(color, glint.color(point, (0.66 - 0.30 * charge) * opacity));
        }
        color
    }

    /// The light that runs across the three screens with the slider, 0..1 at a mark x.
    fn power(&self, x: f32) -> f32 {
        const SOFT: f32 = 95.0;
        let front = -MARK_HALF_WIDTH - SOFT * 0.5 + self.lit * (2.0 * MARK_HALF_WIDTH + SOFT);
        let share = ((front - x) / SOFT + 0.5).clamp(0.0, 1.0);
        share * share * (3.0 - 2.0 * share)
    }

    /// One picture spread over all three screens, brightest under the sun.
    /// A dawn sky in the accent: a bright glow low in the middle screen, deeper toward the
    /// edges and the top.
    fn picture(&self, point: Pos2, opacity: f32) -> Color32 {
        let distance = ((point - pos2(0.0, 126.0)) / vec2(172.0, 112.0)).length();
        let sky = ((118.0 - point.y) / 56.0).clamp(0.0, 1.0) * 0.28;
        alpha(
            mix(sample(&self.picture, distance), BLACK, sky),
            self.power(point.x) * self.screen * opacity,
        )
    }

    fn monitor(
        &self,
        canvas: &mut Canvas,
        spec: &Monitor,
        to_mark: &impl Fn(Pos2) -> Pos2,
        opacity: f32,
        charge: f32,
    ) {
        if opacity <= 0.0 {
            return;
        }
        let look = self.look;
        let (half, scale) = (spec.half, self.layout.scale);
        let foot_center = self.place(to_mark(pos2(0.0, spec.foot.2)));
        let ground = self.place(to_mark(pos2(spec.foot.0, spec.foot.2))) - foot_center;
        canvas.glow(
            foot_center,
            vec2(
                ground.length() * 1.75,
                4.5 * scale * self.flight * half.x / MIDDLE.half.x,
            ),
            &[
                (0.0, alpha(BLACK, look.shadow * opacity)),
                (1.0, Color32::TRANSPARENT),
            ],
        );

        let neck = rounded_rect(
            pos2(-spec.neck.0, half.y - 2.0),
            pos2(spec.neck.0, spec.neck.1),
            0.8,
            8.0,
        );
        let rod = levels(
            pos2(-spec.neck.0, 0.0),
            pos2(spec.neck.0, 0.0),
            [(0.0, 0.50), (0.38, 0.97), (1.0, 0.28)],
        );
        self.steel(canvas, &neck, to_mark, &rod, opacity, charge);
        let foot = rounded_rect(
            pos2(-spec.foot.0, spec.foot.1),
            pos2(spec.foot.0, spec.foot.2),
            1.8,
            10.0,
        );
        let slab = levels(
            pos2(0.0, spec.foot.1),
            pos2(0.0, spec.foot.2),
            [(0.0, 1.0), (0.35, 0.72), (1.0, 0.18)],
        );
        self.steel(canvas, &foot, to_mark, &slab, opacity, charge);

        // The bezel is a band of steel around the glass, lit from the upper left.
        let outer = rounded_rect(
            pos2(-half.x, -half.y),
            pos2(half.x, half.y),
            spec.radius,
            10.0,
        );
        let glass_min = pos2(-half.x + spec.bezel.0, -half.y + spec.bezel.0);
        let glass_max = pos2(half.x - spec.bezel.0, half.y - spec.bezel.1);
        let inner = band_contour(&outer, glass_min, glass_max);
        let rim = levels(
            pos2(-half.x, -half.y),
            pos2(half.x, half.y),
            [(0.0, 1.0), (0.30, 0.78), (0.68, 0.30), (1.0, 0.66)],
        );
        let place = |point| self.place(to_mark(point));
        let metal = &look.metal;
        let glint = self.glint.filter(|glint| glint.crosses(&outer, to_mark));
        canvas.band(&outer, &inner, &place, &|point| {
            self.steel_color(rim(point), to_mark(point), opacity, charge, glint)
        });

        // Dark glass, a soft reflection, then the picture as the light reaches it.
        let glass = rounded_rect(
            glass_min - vec2(0.4, 0.4),
            glass_max + vec2(0.4, 0.4),
            (spec.radius - spec.bezel.0).max(1.2),
            12.0,
        );
        let depth = radial(
            pos2(0.0, -half.y * 0.35),
            vec2(half.x * 1.2, half.x * 1.2),
            [
                (0.0, look.glass[0]),
                (0.45, look.glass[1]),
                (1.0, look.glass[2]),
            ],
        );
        let reflection = linear(
            glass_min,
            pos2(-half.x * 0.05, half.y * 0.55),
            [
                (0.0, alpha(metal.light, 0.11)),
                (0.55, alpha(metal.light, 0.035)),
                (1.0, Color32::TRANSPARENT),
            ],
        );
        let glint = self.glint.filter(|glint| {
            glint.crosses(&glass, to_mark) && self.power(to_mark(glass_min).x) < 1.0
        });
        // Dark glass, the picture as the light reaches it, and a reflection that stays on the
        // glass over the picture, so that it reads as glossy. One layer for the CPU renderer.
        canvas.fill(&glass, &place, &|local| {
            let point = to_mark(local);
            let mut color = alpha(depth(local), opacity);
            if self.lit > 0.0 {
                color = over(color, self.picture(point, opacity));
            }
            color = over(color, alpha(reflection(local), opacity));
            if let Some(glint) = glint {
                color = over(
                    color,
                    glint.color(point, 0.20 * (1.0 - self.power(point.x)) * opacity),
                );
            }
            color
        });
        canvas.outline(
            &glass,
            &place,
            0.6 * scale * self.flight,
            alpha(metal.tone(0.06), 0.85 * opacity),
        );
        canvas.outline(
            &outer,
            &place,
            0.5 * scale * self.flight,
            alpha(metal.tone(1.0), 0.55 * opacity),
        );
    }

    fn sun(&self, canvas: &mut Canvas, sun_opacity: f32) {
        let t = self.t;
        let look = self.look;
        let rise = SPRING.at(span(t, SUN_START, SUN_RISEN));
        let center = pos2(SUN.x, SUN_HIDDEN + (SUN.y - SUN_HIDDEN) * rise);
        let charge_now = charge(t);
        let scale = self.layout.scale * self.flight;

        // The sun brightens with the slider and flares at the charge.
        let shine = (0.25 + 0.45 * self.lit + 0.55 * charge_now).min(1.0) * sun_opacity;
        canvas.glow(
            self.place(center),
            vec2(1.0, 1.0) * SUN_RADIUS * 3.4 * scale,
            &[
                (0.0, alpha(mix(look.accent, WHITE, 0.25), 0.55 * shine)),
                (0.30, alpha(look.accent, 0.30 * shine)),
                (1.0, Color32::TRANSPARENT),
            ],
        );

        for index in 0..RAYS {
            let start = RAY_START + index as f32 * RAY_STAGGER;
            let opacity = ease(t, start, start + 120.0) * self.out;
            if opacity <= 0.0 {
                continue;
            }
            let length = 0.12 + 0.88 * SPRING.at(span(t, start, start + RAY_OPEN));
            let angle = std::f32::consts::PI * (1.0 - index as f32 / (RAYS - 1) as f32);
            let direction = vec2(angle.cos(), -angle.sin());
            let from = center + direction * RAY_INNER;
            let to = center + direction * (RAY_INNER + RAY_LENGTH * length);
            let ray = capsule(from, to, 4.6, 3.2);
            // A ridge along the ray, its upper side catching the light.
            let side = vec2(-direction.y, direction.x);
            let side = if side.y > 0.0 || (side.y == 0.0 && side.x > 0.0) {
                -side
            } else {
                side
            };
            let ridge = levels(
                from + side * 2.3,
                from - side * 2.3,
                [(0.0, 1.0), (0.45, 0.80), (0.55, 0.42), (1.0, 0.62)],
            );
            let ray_charge = charge(t - (index as f32 - 3.0).abs() * CHARGE_STAGGER * 0.5);
            self.steel(canvas, &ray, &|point| point, &ridge, opacity, ray_charge);
        }

        if sun_opacity <= 0.0 {
            return;
        }
        let disc = ellipse(center, vec2(SUN_RADIUS, SUN_RADIUS), 40);
        let highlight = center + vec2(-0.38, -0.45) * SUN_RADIUS;
        let gloss = move |point: Pos2| {
            let distance = (point - highlight).length() / (SUN_RADIUS * 1.55);
            if distance < 0.55 {
                1.0 - 0.34 * distance / 0.55
            } else {
                0.66 - 0.50 * ((distance - 0.55) / 0.45).min(1.0)
            }
        };
        self.steel(
            canvas,
            &disc,
            &|point| point,
            &gloss,
            sun_opacity,
            charge_now,
        );
        // The face lights up as the brightness rises.
        let light = (0.55 * self.lit + 0.45 * charge_now).min(1.0) * sun_opacity;
        if light > 0.0 {
            let face = radial(
                highlight,
                vec2(1.0, 1.0) * SUN_RADIUS * 1.7,
                [
                    (0.0, mix(look.metal.light, WHITE, 0.85)),
                    (0.5, mix(look.accent, WHITE, 0.55)),
                    (1.0, look.accent),
                ],
            );
            canvas.fill(&disc, &|point| self.place(point), &|point| {
                alpha(face(point), light)
            });
        }
        canvas.outline(
            &ellipse(center, vec2(SUN_RADIUS, SUN_RADIUS) - vec2(0.3, 0.3), 40),
            &|point| self.place(point),
            0.6 * scale,
            alpha(look.metal.tone(1.0), 0.6 * sun_opacity),
        );
    }

    /// The quiet lights of the room: a cool one at the top right, a warm one at the bottom left
    /// and the accent halo behind the mark. They stay still until they fade with the name, so
    /// the CPU renderer draws them once.
    fn lights(&self, strength: f32) -> [Light; 3] {
        let look = self.look;
        let viewport = self.layout.viewport;
        let edge = viewport.width().min(viewport.height());
        let radius = MARK_HEIGHT * 1.2 * self.layout.scale;
        [
            Light {
                center: viewport.lerp_inside(vec2(0.94, 0.06)),
                radius: vec2(edge, edge) * 1.1,
                stops: [
                    (0.0, alpha(look.accent, 0.09 * strength)),
                    (0.5, alpha(look.accent, 0.025 * strength)),
                    (1.0, Color32::TRANSPARENT),
                ],
            },
            Light {
                center: viewport.lerp_inside(vec2(0.03, 0.98)),
                radius: vec2(edge, edge) * 0.85,
                stops: [
                    (0.0, alpha(WARM, 0.035 * strength)),
                    (0.5, alpha(WARM, 0.0175 * strength)),
                    (1.0, Color32::TRANSPARENT),
                ],
            },
            Light {
                center: self.layout.mark(pos2(0.0, 92.0)),
                radius: vec2(radius, radius),
                stops: [
                    (
                        0.0,
                        alpha(mix(look.backdrop, look.accent, look.halo.0), strength),
                    ),
                    (
                        0.5,
                        alpha(
                            mix(look.backdrop, look.accent, look.halo.1),
                            0.64 * strength,
                        ),
                    ),
                    (1.0, Color32::TRANSPARENT),
                ],
            },
        ]
    }

    fn mark(&self, canvas: &mut Canvas) {
        let t = self.t;
        let look = self.look;
        let layout = self.layout;
        let scale = layout.scale * self.flight;
        // The charge blooms in the accent around the sun.
        let bloom = charge(t) * self.out;
        if bloom > 0.0 {
            let radius = MARK_HEIGHT * 0.95 * scale;
            canvas.glow(
                layout.focus(),
                vec2(radius, radius),
                &[
                    (0.0, alpha(look.accent, 0.42 * bloom)),
                    (0.45, alpha(look.accent, 0.13 * bloom)),
                    (1.0, Color32::TRANSPARENT),
                ],
            );
        }
        for (begin, strength) in PULSES {
            let pulse = span(t, begin, begin + PULSE_LENGTH);
            if pulse > 0.0 && pulse < 1.0 {
                let radius = MARK_HEIGHT * scale * (0.10 + 1.05 * STANDARD.at(pulse));
                canvas.outline(
                    &ellipse(layout.focus(), vec2(radius, radius), 72),
                    &|point| point,
                    1.5 * self.flight,
                    alpha(
                        look.accent,
                        0.5 * (1.0 - pulse).powi(2) * strength * self.out,
                    ),
                );
            }
        }

        let sun_opacity = ease(t, SUN_START, SUN_START + 140.0) * self.out;
        self.sun(canvas, sun_opacity);

        for (index, side) in [-1.0_f32, 1.0].into_iter().enumerate() {
            let start = SIDE_STARTS[index];
            let side_opacity = ease(t, start, start + SIDE_VISIBLE) * self.out;
            let spread = SPRING.at(span(t, start, start + SIDE_OPEN));
            let center = pos2(side * SIDE_OFFSET * (0.42 + 0.58 * spread), SIDE_CENTER_Y);
            let turn = SIDE_TURN * spread;
            let size = 0.88 + 0.12 * spread;
            let to_mark = move |point: Pos2| {
                // The outer edge comes toward the viewer: taller, while the inner edge recedes.
                let across = point.x / SIDE.half.x;
                let depth = 1.0 + 0.5 * turn * across * side;
                center + vec2(point.x * SIDE_NARROWING, point.y * depth) * size
            };
            self.monitor(
                canvas,
                &SIDE,
                &to_mark,
                side_opacity,
                charge(t - 2.0 * CHARGE_STAGGER),
            );
        }

        // The middle monitor is solid early, so the side ones can hide behind it.
        let opacity = ease(t, BODY_START, BODY_VISIBLE) * self.out;
        let settle = DECELERATE.at(span(t, BODY_START, BODY_SETTLED));
        let grow = 0.88 + 0.12 * settle;
        let rise = 6.0 * (1.0 - settle);
        let center = pos2(0.0, 62.0 + MIDDLE.half.y + rise);
        self.monitor(
            canvas,
            &MIDDLE,
            &move |point: Pos2| center + point.to_vec2() * grow,
            opacity,
            charge(t - CHARGE_STAGGER),
        );
    }

    /// The brightness slider under the name: the track draws out from its center, the knob
    /// slides to full with a little spring and the two suns at its ends mark dim and bright.
    fn rule(&self, canvas: &mut Canvas, text_opacity: f32) {
        let t = self.t;
        let look = self.look;
        let drawn = ease(t, TRACK_START, TRACK_DRAWN);
        let out = text_opacity;
        if drawn <= 0.0 || out <= 0.0 {
            return;
        }
        let charge_now = charge(t);
        let middle = pos2(self.layout.viewport.center().x, self.layout.rule_y);
        let place = |point: Pos2| self.fly(middle + point.to_vec2());
        let value = level(t);
        let knob = -RULE_HALF + 2.0 * RULE_HALF * value;
        let half = RULE_HALF * drawn;
        // The knob shows once the track has reached it.
        let knob_visible = ease(t, KNOB_START, KNOB_START + 160.0)
            * ((half + 4.0 - knob.abs()) / 10.0).clamp(0.0, 1.0);
        let knob_opacity = knob_visible * out;

        let track = rounded_rect(pos2(-half, -1.5), pos2(half, 1.5), 1.5, 8.0);
        canvas.fill_flat(&track, &place, &|_| alpha(look.track, out));
        for tick in 0..=10 {
            let x = -RULE_HALF + tick as f32 * RULE_HALF / 5.0;
            let appear = ((drawn - x.abs() / RULE_HALF) * 6.0 + 0.2).clamp(0.0, 1.0);
            if appear <= 0.0 {
                continue;
            }
            let major = tick % 5 == 0;
            let height = if major { 6.0 } else { 3.5 };
            let passed = ((knob - x) / 6.0 + 0.5).clamp(0.0, 1.0) * knob_visible;
            let color = mix(
                alpha(look.muted, if major { 0.55 } else { 0.38 }),
                alpha(
                    mix(look.accent, WHITE, 0.15 * charge_now),
                    if major { 0.95 } else { 0.75 },
                ),
                passed,
            );
            canvas.fill_flat(
                &capsule(pos2(x, -5.5 - height), pos2(x, -5.5), 1.3, 1.3),
                &place,
                &|_| alpha(color, appear * out),
            );
        }
        let left = -half;
        if knob_opacity > 0.0 && knob > left {
            let reach = knob.min(half);
            let fill = rounded_rect(pos2(left, -1.5), pos2(reach, 1.5), 1.5, 6.0);
            let ramp = linear(
                pos2(left, 0.0),
                pos2(knob.max(left + 1.0), 0.0),
                [
                    (0.0, alpha(look.accent, 0.55)),
                    (1.0, mix(look.accent, WHITE, 0.18 + 0.25 * charge_now)),
                ],
            );
            canvas.fill_flat(&fill, &place, &|point| alpha(ramp(point), knob_opacity));
        }

        // Dim and bright suns at the two ends.
        let ends = ease(t, TRACK_START + 140.0, TRACK_DRAWN + 40.0) * out;
        if ends > 0.0 {
            let dim = pos2(-RULE_HALF - GLYPH_OFFSET, 0.0);
            canvas.outline(
                &ellipse(dim, vec2(2.6, 2.6), 14),
                &place,
                1.1,
                alpha(look.muted, 0.75 * ends),
            );
            for ray in 0..8 {
                let direction = egui::Vec2::angled(ray as f32 * std::f32::consts::FRAC_PI_4);
                canvas.fill_flat(
                    &capsule(dim + direction * 4.6, dim + direction * 6.0, 1.1, 1.1),
                    &place,
                    &|_| alpha(look.muted, 0.75 * ends),
                );
            }
            let full = ((value - 0.82) / 0.18).clamp(0.0, 1.0);
            let bright = pos2(RULE_HALF + GLYPH_OFFSET, 0.0);
            let swell = 1.0 + 6.0 * (value - 1.0).max(0.0) + 0.18 * charge_now;
            let color = mix(
                alpha(look.muted, 0.75),
                mix(look.accent, WHITE, 0.2 * charge_now),
                full,
            );
            if full > 0.0 {
                canvas.glow(
                    self.fly(middle + bright.to_vec2()),
                    vec2(15.0, 15.0) * self.flight,
                    &[
                        (
                            0.0,
                            alpha(look.accent, (0.25 * full + 0.35 * charge_now) * ends),
                        ),
                        (1.0, Color32::TRANSPARENT),
                    ],
                );
            }
            canvas.fill_flat(
                &ellipse(bright, vec2(3.4, 3.4) * swell, 16),
                &place,
                &|_| alpha(color, ends),
            );
            for ray in 0..8 {
                let direction = egui::Vec2::angled(ray as f32 * std::f32::consts::FRAC_PI_4);
                canvas.fill_flat(
                    &capsule(
                        bright + direction * 5.4 * swell,
                        bright + direction * 8.6 * swell,
                        1.5,
                        1.5,
                    ),
                    &place,
                    &|_| alpha(color, ends),
                );
            }
        }

        if knob_opacity > 0.0 {
            let center = pos2(knob, 0.0);
            canvas.glow(
                self.fly(middle + center.to_vec2()),
                vec2(17.0, 17.0) * self.flight,
                &[
                    (
                        0.0,
                        alpha(
                            look.accent,
                            0.42 * (0.45 + 0.55 * charge_now) * knob_opacity,
                        ),
                    ),
                    (1.0, Color32::TRANSPARENT),
                ],
            );
            canvas.glow(
                self.fly(middle + center.to_vec2() + vec2(0.0, 1.2)),
                vec2(8.5, 8.5) * self.flight,
                &[
                    (0.0, alpha(BLACK, look.shadow * 0.6 * knob_opacity)),
                    (1.0, Color32::TRANSPARENT),
                ],
            );
            canvas.fill_flat(&ellipse(center, vec2(6.5, 6.5), 24), &place, &|_| {
                alpha(
                    mix(look.text, look.accent, 0.10 + 0.45 * charge_now),
                    knob_opacity,
                )
            });
        }
    }
}

/// The inner edge of a bezel band: each point of the outer contour mapped onto the glass
/// rectangle, so that the band can be stitched point to point. Its corners come out rounder than
/// the glass, which covers them.
fn band_contour(outer: &[Pos2], min: Pos2, max: Pos2) -> Vec<Pos2> {
    let bounds = outer.iter().fold(Rect::NOTHING, |rect, point| {
        rect.union(Rect::from_pos(*point))
    });
    outer
        .iter()
        .map(|point| {
            let u = (point.x - bounds.left()) / bounds.width();
            let v = (point.y - bounds.top()) / bounds.height();
            pos2(egui::lerp(min.x..=max.x, u), egui::lerp(min.y..=max.y, v))
        })
        .collect()
}

/// Draws the scene over the whole window at `moment`.
pub fn paint(ctx: &Context, moment: Moment) {
    let viewport = ctx.viewport_rect();
    let painter = ctx
        .layer_painter(LayerId::new(Order::Tooltip, Id::unique("launch-splash")))
        .with_clip_rect(viewport);
    let theme = if ctx.theme() == egui::Theme::Dark {
        Theme::Dark
    } else {
        Theme::Light
    };
    let look = Look::new(theme);
    let layout = Layout::new(viewport);
    let t = moment.millis;
    let open = STANDARD.at(moment.open());
    let leave = moment.leave();
    let out = 1.0 - STANDARD.at(leave);
    let scene = Scene {
        t,
        look: &look,
        layout,
        flight: 1.0 + FLIGHT * ACCELERATE.at(leave),
        thump: 1.0 + 0.022 * bump(span(t, CHARGE_START, CHARGE_START + 240.0)),
        out,
        glint: Glint::at(t, look.accent),
        lit: ((level(t) - KNOB_FROM) / (1.0 - KNOB_FROM)).max(0.0),
        picture: look.picture,
        screen: SCREEN_ON + (1.0 - SCREEN_ON) * charge(t - CHARGE_STAGGER),
    };

    // The backdrop and its lights are one opaque layer. They stay unchanged for most of the
    // scene, so the CPU renderer keeps them from frame to frame; the clip rectangles keep the
    // backdrop and the moving mark in separate primitives.
    let lights = scene.lights(moment.text());
    let room = |point: Pos2| {
        lights
            .iter()
            .fold(look.backdrop, |color, light| over(color, light.at(point)))
    };
    let mut backdrop = Canvas::new(ctx.pixels_per_point());
    if open <= 0.0 {
        backdrop.shade_rect(viewport, 16.0, &room);
    } else if open < 1.0 {
        let radius = (layout.reach() * open / IRIS_CLEAR).max(1.0);
        let focus = layout.focus();
        if lights.iter().any(|light| light.stops[0].1.a() > 0) {
            backdrop.around_opening(viewport, focus, radius, IRIS_CLEAR, &room);
        } else {
            backdrop.around_opening(viewport, focus, radius, IRIS_CLEAR, &|_| look.backdrop);
        }
    }
    painter.add(Shape::mesh(backdrop.mesh));
    if out > 0.0 {
        let mut mark = Canvas::new(ctx.pixels_per_point());
        scene.mark(&mut mark);
        painter
            .with_clip_rect(viewport.expand(1.0))
            .add(Shape::mesh(mark.mesh));
    }

    let text = moment.text() * out;
    if text <= 0.0 {
        return;
    }
    let charge_now = charge(t);
    let title = ease(t, TITLE_START, TITLE_VISIBLE) * text;
    let max_width = viewport.width() - 32.0;
    if title > 0.0 {
        let font = fitted(
            &painter,
            "Multi-Monitor Brightness",
            crate::theme::title_font(ctx, TITLE_SIZE),
            max_width,
        );
        painter.text(
            scene.fly(pos2(
                viewport.center().x,
                layout.title_top + 6.0 * (1.0 - title),
            )),
            Align2::CENTER_TOP,
            "Multi-Monitor Brightness",
            font,
            alpha(mix(look.text, look.accent, charge_now * 0.85), title),
        );
    }
    let mut rule = Canvas::new(ctx.pixels_per_point());
    scene.rule(&mut rule, text);
    painter.add(Shape::mesh(rule.mesh));
    let caption = ease(t, CAPTION_START, CAPTION_VISIBLE) * text;
    if caption > 0.0 {
        let words = crate::i18n::current(ctx)
            .text("Brightness control without leaving the keyboard.")
            .trim_end_matches('.');
        let font = fitted(
            &painter,
            words,
            FontId::proportional(CAPTION_SIZE),
            max_width,
        );
        painter.text(
            scene.fly(pos2(
                viewport.center().x,
                layout.caption_top + 6.0 * (1.0 - caption),
            )),
            Align2::CENTER_TOP,
            words,
            font,
            alpha(look.muted, caption),
        );
    }
}

/// The font at its size, or smaller so that the text fits on one line.
fn fitted(painter: &egui::Painter, text: &str, font: FontId, width: f32) -> FontId {
    let measured = painter
        .layout_no_wrap(text.to_owned(), font.clone(), Color32::WHITE)
        .size()
        .x;
    if measured <= width || measured <= 0.0 {
        font
    } else {
        FontId::new((font.size * width / measured).floor().max(9.0), font.family)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_open_hides_the_controls_until_the_iris() {
        for millis in [0.0, 15.0, 120.0, 400.0, 900.0, OPEN_START] {
            let moment = Moment {
                millis,
                dismissed: 0.0,
            };
            assert!(moment.content_scale().is_none());
            assert!(!moment.finished());
        }
        let opening = Moment {
            millis: (OPEN_START + END) * 0.5,
            dismissed: 0.0,
        };
        assert!((0.92..1.0).contains(&opening.content_scale().unwrap()));
        let end = Moment {
            millis: END,
            dismissed: 0.0,
        };
        assert_eq!(end.content_scale(), Some(1.0));
        assert!(end.finished());
    }

    #[test]
    fn a_click_runs_the_ending_from_any_point() {
        let early = Moment {
            millis: 200.0,
            dismissed: 0.5,
        };
        assert!(early.content_scale().is_some());
        assert!(early.text() < 0.2);
        assert!(early.leave() >= 0.5);
        assert!(
            Moment {
                millis: 200.0,
                dismissed: 1.0
            }
            .finished()
        );
    }

    #[test]
    fn the_slider_fills_and_settles_at_full() {
        assert_eq!(level(0.0), KNOB_FROM);
        let peak = (KNOB_START as i32..KNOB_END as i32)
            .map(|t| level(t as f32))
            .fold(0.0, f32::max);
        assert!((1.0..1.05).contains(&peak), "{peak}");
        assert!((level(KNOB_END) - 1.0).abs() < 1e-4);
        assert!(level(CHARGE_START) > 0.99);
    }

    #[test]
    fn the_scene_stays_centered_and_inside_every_window() {
        for size in [
            vec2(360.0, 276.0),
            vec2(360.0, 510.0),
            vec2(360.0, 640.0),
            vec2(640.0, 540.0),
            vec2(1280.0, 900.0),
        ] {
            let viewport = Rect::from_min_size(pos2(0.0, 0.0), size);
            let layout = Layout::new(viewport);
            let bounds = layout.bounds();
            assert!(viewport.contains_rect(bounds), "{size:?}: {bounds:?}");
            assert!((bounds.center().x - viewport.center().x).abs() < 0.5);
            let top = bounds.top() - viewport.top();
            let bottom = viewport.bottom() - bounds.bottom();
            assert!((top - bottom).abs() < 1.0, "{size:?}");
            assert!(viewport.contains(layout.focus()));
        }
    }
}
