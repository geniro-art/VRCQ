//! Pixels shared by the native title bar and the executable's icon resource.

// The outline and the white inset both narrow towards the right.
fn bubble(x: f32, y: f32, inner: bool) -> f32 {
    let (left, top, bottom, radius, tip_y, tip_radius) = if inner {
        (11.0, 5.5, 47.0, 5.0, 56.0, 0.0)
    } else {
        (8.0, 2.5, 52.0, 8.0, 59.0, 3.0)
    };
    let u = x.clamp(left, 56.0);
    let v = y.clamp(top + u / 10.0 + radius, bottom - u / 20.0 - radius);
    let body = (x - u).hypot(y - v) - radius;

    // The lower right tail has a vertical edge and a 45-degree diagonal.
    let (dx, dy) = (x - 53.0, y - tip_y);
    let tail = if dy > 0.0 && dy > -dx {
        dx.hypot(dy)
    } else {
        dx.max((dy - dx) / std::f32::consts::SQRT_2)
    };
    let edge = body.min((tail - tip_radius).max(39.0 - y));
    (0.5 - edge).clamp(0.0, 1.0)
}

pub fn pixels() -> Vec<u8> {
    let mut out = Vec::with_capacity(64 * 64 * 4);
    for y in 0..64 {
        for x in 0..64 {
            let (x, y) = (x as f32 + 0.5, y as f32 + 0.5);
            let alpha = bubble(x, y, false);
            let white = bubble(x, y, true);
            // The Q has a short straight section between two semicircles.
            let ring = ((x - 32.0).hypot(y - y.clamp(25.0, 28.0)) - 9.0).abs();
            let nearest = ((x + y + 4.0) / 2.0).clamp(35.0, 42.0);
            let slash = (x - nearest).hypot(y - (nearest - 4.0));
            let ink = (2.75 - ring.min(slash)).clamp(0.0, 1.0);
            let gray = (255.0 * white * (1.0 - ink)).round() as u8;
            out.extend([gray, gray, gray, (255.0 * alpha).round() as u8]);
        }
    }
    out
}
