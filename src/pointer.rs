//! The mouse pointer over the dashboard: a wasp's tail end, whose stinger points where you click.
use eframe::egui::{self, Vec2, vec2};

/// The picture is this large at a screen scale of 100%.
const SIZE: f32 = 40.0;
/// Where the point of the stinger is, in the picture.
const TIP: f32 = 1.5;

#[derive(Default)]
pub struct Pointer { drawn: Option<(f32, egui::CustomCursorImage)> }

impl Pointer {
    /// Call in every frame. Draws it again when the window moves to a screen with another scale.
    pub fn show(&mut self, ctx: &egui::Context, stinger: bool) {
        if !stinger { ctx.set_cursor_image(None); return; }
        let scale = ctx.native_pixels_per_point().unwrap_or(1.0).clamp(1.0, 4.0);
        if self.drawn.as_ref().is_none_or(|d| d.0 != scale) { self.drawn = Some((scale, image(scale))); }
        ctx.set_cursor_image(self.drawn.as_ref().map(|d| d.1.clone()));
    }
}

fn image(scale: f32) -> egui::CustomCursorImage {
    let n = (SIZE * scale).round() as u16;
    let tip = (TIP * scale) as u16;
    egui::CustomCursorImage { rgba: draw(n as usize, scale).into(), size: [n, n], hotspot: [tip, tip] }
}

/// Half as wide as the body is at `y` from the tip, and whether that is the stinger.
fn half(y: f32) -> (f32, bool) {
    const STING: f32 = 15.0;
    const END: f32 = 43.0;
    if !(0.0..=END).contains(&y) { return (-1.0, false); }
    if y < STING { return (0.25 + 1.9 * (y / STING).powf(0.8), true); }
    // round towards the stinger, widest past the middle, cut off by the waist
    let t = (y - STING) / (END - STING);
    (8.9 * (t.powf(0.62) * (1.0 - t).powf(0.42)) * 1.75, false)
}

/// Color and cover of the point `p`, with the tip at 0,0 and the body towards the lower right.
fn at(p: Vec2) -> Option<[f32; 3]> {
    let along = vec2(0.62, 0.785); // leans like a normal pointer
    let (y, x) = (p.dot(along), p.dot(vec2(along.y, -along.x)));
    let x = x - 0.0035 * y * y; // slightly bent
    let (w, sting) = half(y);
    const EDGE: f32 = 1.5;
    // the outline goes on past the back end and closes round there
    let (around, _) = half(if y > 29.0 { 29.0 + (y - 29.0) * 14.0 / (14.0 + EDGE) } else { y });
    let edge = EDGE * ((43.0 + EDGE - y) / 3.0).clamp(0.0, 1.0).sqrt();
    if y < -EDGE || y > 43.0 + EDGE || x.abs() > w.max(around).max(0.0) + edge { return None; }
    if x.abs() > w { return Some([18.0, 15.0, 4.0]); } // outline, for on yellow
    let round = x / w.max(0.1); // -1 to 1 across
    let light = 1.0 - 0.45 * (round + 0.35).powi(2);
    let base = if sting { [255.0, 214.0, 130.0] } else {
        // bands that bow around the body
        let band = ((y - 15.0 + 2.2 * round * round) / 5.8).rem_euclid(1.0);
        if band < 0.42 { [44.0, 38.0, 16.0] } else { [250.0, 214.0, 36.0] }
    };
    Some(base.map(|c: f32| c * light.clamp(0.4, 1.0)))
}

fn draw(n: usize, scale: f32) -> Vec<u8> {
    const FINE: usize = 6;
    let mut out = Vec::with_capacity(n * n * 4);
    for py in 0..n { for px in 0..n {
        let (mut sum, mut hits) = ([0.0; 3], 0.0);
        for i in 0..FINE * FINE {
            let sub = vec2((i % FINE) as f32 + 0.5, (i / FINE) as f32 + 0.5) / FINE as f32;
            if let Some(c) = at((vec2(px as f32, py as f32) + sub) / scale - Vec2::splat(TIP)) { hits += 1.0; for k in 0..3 { sum[k] += c[k]; } }
        }
        out.extend(sum.map(|c| if hits > 0.0 { (c / hits) as u8 } else { 0 }));
        out.push((255.0 * hits / (FINE * FINE) as f32) as u8);
    } }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn it_points_at_the_hotspot_and_fits() {
        for scale in [1.0, 1.25, 1.5, 2.0, 4.0] {
            let i = image(scale);
            let [w, h] = i.size.map(usize::from);
            assert_eq!(i.rgba.len(), w * h * 4);
            let alpha = |x: usize, y: usize| i.rgba[(y * w + x) * 4 + 3];
            let [x, y] = i.hotspot.map(usize::from);
            assert!(alpha(x, y) > 100, "scale {scale}: {}", alpha(x, y));
            // nothing cut off at the right and bottom
            for k in 0..w { assert_eq!((alpha(w - 1, k), alpha(k, h - 1)), (0, 0), "scale {scale}"); }
        }
    }
    /// For looking at it: writes the raw picture where POINTER_OUT says.
    #[test]
    fn write_it() {
        let Ok(to) = std::env::var("POINTER_OUT") else { return };
        for s in [1.0, 1.5, 8.0] { std::fs::write(format!("{to}/pointer-{s}.rgba"), draw((SIZE * s) as usize, s)).unwrap(); }
    }
}
