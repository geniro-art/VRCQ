//! The app icon. Every size and format is drawn from the constants below.

use std::f32::consts::SQRT_2;

struct Bubble {
    left: f32,
    top: f32,
    bottom: f32,
    radius: f32,
    tip_y: f32,
    tip_radius: f32,
}

const OUTLINE: Bubble = Bubble {
    left: 8.0,
    top: 2.5,
    bottom: 52.0,
    radius: 8.0,
    tip_y: 59.0,
    tip_radius: 3.0,
};
const INSET: Bubble = Bubble {
    left: 11.0,
    top: 5.5,
    bottom: 47.0,
    radius: 5.0,
    tip_y: 56.0,
    tip_radius: 0.0,
};
const RIGHT: f32 = 56.0;
const TAIL_X: f32 = 53.0;
const TAIL_TOP: f32 = 39.0;
const TOP_SLOPE: f32 = 10.0;
const BOTTOM_SLOPE: f32 = 20.0;

// The Q has a short straight section between two semicircles.
const RING_X: f32 = 32.0;
const RING_TOP: f32 = 25.0;
const RING_BOTTOM: f32 = 28.0;
const RING_RADIUS: f32 = 9.0;
// Its slash runs at 45 degrees, from one x to the other.
const SLASH: (f32, f32) = (35.0, 42.0);
const SLASH_RISE: f32 = 4.0;
const STROKE: f32 = 4.5;

impl Bubble {
    // The outline and the white inset both narrow towards the right.
    fn top_at(&self, x: f32) -> f32 {
        self.top + x / TOP_SLOPE
    }

    fn bottom_at(&self, x: f32) -> f32 {
        self.bottom - x / BOTTOM_SLOPE
    }

    fn coverage(&self, x: f32, y: f32, scale: f32) -> f32 {
        let u = x.clamp(self.left, RIGHT);
        let v = y.clamp(
            self.top_at(u) + self.radius,
            self.bottom_at(u) - self.radius,
        );
        let body = (x - u).hypot(y - v) - self.radius;

        // The lower right tail has a vertical edge and a 45-degree diagonal.
        let (dx, dy) = (x - TAIL_X, y - self.tip_y);
        let tail = if dy > 0.0 && dy > -dx {
            dx.hypot(dy)
        } else {
            dx.max((dy - dx) / SQRT_2)
        };
        let edge = body.min((tail - self.tip_radius).max(TAIL_TOP - y));
        (0.5 - edge * scale).clamp(0.0, 1.0)
    }

    /// One closed clockwise contour, starting at the top left.
    fn path(&self) -> String {
        let (left, r, tip_y, tip_r) = (self.left, self.radius, self.tip_y, self.tip_radius);
        let (top_left, top_right) = (self.top_at(left), self.top_at(RIGHT));
        let (bottom_left, bottom_right) = (self.bottom_at(left), self.bottom_at(RIGHT));
        // Offsetting the tail by the tip radius keeps its edges tangent to the tip's arc.
        let (tail_right, offset) = (TAIL_X + tip_r, tip_r / SQRT_2);
        // The diagonal is y = x + rise, up to the point where it meets the body.
        let rise = tip_y - TAIL_X + 2.0 * offset;
        let join = (self.bottom - rise) / (1.0 + 1.0 / BOTTOM_SLOPE);
        format!(
            "M{left:.2} {top_left:.2}L{RIGHT:.2} {top_right:.2}\
             A{r} {r} 0 0 1 {:.2} {:.2}V{:.2}A{r} {r} 0 0 1 {RIGHT:.2} {bottom_right:.2}\
             L{tail_right:.2} {:.2}V{tip_y:.2}A{tip_r} {tip_r} 0 0 1 {:.2} {:.2}\
             L{join:.2} {:.2}L{left:.2} {bottom_left:.2}\
             A{r} {r} 0 0 1 {:.2} {:.2}V{:.2}A{r} {r} 0 0 1 {left:.2} {top_left:.2}Z",
            RIGHT + r,
            top_right + r,
            bottom_right - r,
            self.bottom_at(tail_right),
            TAIL_X - offset,
            tip_y + offset,
            join + rise,
            left - r,
            bottom_left - r,
            top_left + r,
        )
    }

    /// The contour halfway between two others.
    fn between(a: &Self, b: &Self) -> Self {
        let mid = |a: f32, b: f32| (a + b) / 2.0;
        Self {
            left: mid(a.left, b.left),
            top: mid(a.top, b.top),
            bottom: mid(a.bottom, b.bottom),
            radius: mid(a.radius, b.radius),
            tip_y: mid(a.tip_y, b.tip_y),
            tip_radius: mid(a.tip_radius, b.tip_radius),
        }
    }
}

fn letter() -> String {
    let (left, right, r) = (RING_X - RING_RADIUS, RING_X + RING_RADIUS, RING_RADIUS);
    let (start, end) = SLASH;
    format!(
        "M{left} {RING_TOP}A{r} {r} 0 0 1 {right} {RING_TOP}V{RING_BOTTOM}\
         A{r} {r} 0 0 1 {left} {RING_BOTTOM}ZM{start} {}L{end} {}",
        start - SLASH_RISE,
        end - SLASH_RISE,
    )
}

/// Fill in the icon placeholders of an HTML or SVG template.
#[allow(dead_code)]
pub fn fill(template: &str) -> String {
    template
        .replace("/*ICON_OUTLINE*/", &OUTLINE.path())
        .replace("/*ICON_INSET*/", &INSET.path())
        .replace("/*ICON_BORDER*/", &Bubble::between(&OUTLINE, &INSET).path())
        .replace("/*ICON_LETTER*/", &letter())
        .replace("/*ICON_STROKE*/", &STROKE.to_string())
}

#[allow(dead_code)]
pub fn pixels() -> Vec<u8> {
    render(64)
}

/// Draw the 64-unit design as a square RGBA image, with one-pixel edges.
#[allow(dead_code)]
pub fn render(size: u16) -> Vec<u8> {
    let scale = f32::from(size) / 64.0;
    let mut out = Vec::with_capacity(usize::from(size).pow(2) * 4);
    for y in 0..size {
        for x in 0..size {
            let (x, y) = ((f32::from(x) + 0.5) / scale, (f32::from(y) + 0.5) / scale);
            let alpha = OUTLINE.coverage(x, y, scale);
            let white = INSET.coverage(x, y, scale);
            let ring = ((x - RING_X).hypot(y - y.clamp(RING_TOP, RING_BOTTOM)) - RING_RADIUS).abs();
            let nearest = ((x + y + SLASH_RISE) / 2.0).clamp(SLASH.0, SLASH.1);
            let slash = (x - nearest).hypot(y - (nearest - SLASH_RISE));
            let ink = (0.5 + (STROKE / 2.0 - ring.min(slash)) * scale).clamp(0.0, 1.0);
            let gray = (255.0 * white * (1.0 - ink)).round() as u8;
            out.extend([gray, gray, gray, (255.0 * alpha).round() as u8]);
        }
    }
    out
}

/// The same design as a vector image.
#[allow(dead_code)]
pub fn svg() -> String {
    fill(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64">
<path d="/*ICON_OUTLINE*/"/>
<path fill="#fff" d="/*ICON_INSET*/"/>
<path fill="none" stroke="#000" stroke-width="/*ICON_STROKE*/" stroke-linecap="round" d="/*ICON_LETTER*/"/>
</svg>
"##,
    )
}
