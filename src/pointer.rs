//! The mouse pointer over the dashboard: a wasp's tail end, whose stinger points where you click.
use eframe::egui::{self, Vec2, vec2};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Cursor {
    Stingaling,
    /// Painted by assets/pointer/make_pointer.py.
    #[serde(rename = "Stingaling 2.0")]
    Stingaling2,
    /// The one from Windows.
    Normal,
}

impl Cursor {
    pub const ALL: [Cursor; 3] = [Cursor::Stingaling, Cursor::Stingaling2, Cursor::Normal];
    pub fn name(self) -> &'static str {
        match self { Cursor::Stingaling => "Stingaling", Cursor::Stingaling2 => "Stingaling 2.0", Cursor::Normal => "Normal" }
    }
}

/// How large Stingaling is at a screen scale of 100%, and where in it the point of the stinger is.
const SIZE: f32 = 40.0;
const TIP: f32 = 1.5;
/// The same for 2.0.
const SIZE2: f32 = 36.0;
const TIP2: f32 = SIZE2 * 1.5 / 48.0;

#[derive(Default)]
pub struct Pointer { made: Option<(Cursor, f32, egui::CustomCursorImage)> }

impl Pointer {
    /// Call in every frame. Makes it again when the window moves to a screen with another scale.
    pub fn show(&mut self, ctx: &egui::Context, cursor: Cursor) {
        if cursor == Cursor::Normal { ctx.set_cursor_image(None); return; }
        let scale = ctx.native_pixels_per_point().unwrap_or(1.0).clamp(1.0, 4.0);
        if self.made.as_ref().is_none_or(|m| (m.0, m.1) != (cursor, scale)) { self.made = Some((cursor, scale, image(cursor, scale))); }
        ctx.set_cursor_image(self.made.as_ref().map(|m| m.2.clone()));
    }
}

fn image(cursor: Cursor, scale: f32) -> egui::CustomCursorImage {
    let (size, tip) = if cursor == Cursor::Stingaling2 { (SIZE2, TIP2) } else { (SIZE, TIP) };
    let n = (size * scale).round() as u16;
    let tip = (tip * scale) as u16;
    let rgba = if cursor == Cursor::Stingaling2 { shrink(n as usize) } else { draw(n as usize, scale) };
    egui::CustomCursorImage { rgba: rgba.into(), size: [n, n], hotspot: [tip, tip] }
}

/// The painted one, `n` pixels wide. Each pixel is the mean of all it covers, by how opaque that is.
fn shrink(n: usize) -> Vec<u8> {
    let big = eframe::icon_data::from_png_bytes(include_bytes!("../assets/pointer/stingaling-2.0.png")).expect("a png");
    let (from, step) = (big.width as usize, big.width as f32 / n as f32);
    // which pixels of the painting, and how much of each
    let parts = |i: usize| {
        let (a, b) = (i as f32 * step, (i + 1) as f32 * step);
        (a as usize..(b.ceil() as usize).min(from)).map(move |k| (k, b.min(k as f32 + 1.0) - a.max(k as f32)))
    };
    let mut out = Vec::with_capacity(n * n * 4);
    for y in 0..n { for x in 0..n {
        let (mut sum, mut cover) = ([0.0; 3], 0.0);
        for (j, h) in parts(y) { for (i, w) in parts(x) {
            let p = &big.rgba[(j * from + i) * 4..][..4];
            let a = w * h * p[3] as f32;
            cover += a;
            for k in 0..3 { sum[k] += a * p[k] as f32; }
        } }
        out.extend(sum.map(|c| if cover > 0.0 { (c / cover).round() as u8 } else { 0 }));
        out.push((cover / (step * step)).round().min(255.0) as u8);
    } }
    out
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
        for cursor in [Cursor::Stingaling, Cursor::Stingaling2] { for scale in [1.0, 1.25, 1.5, 2.0, 4.0] {
            let i = image(cursor, scale);
            let [w, h] = i.size.map(usize::from);
            assert_eq!(i.rgba.len(), w * h * 4);
            let alpha = |x: usize, y: usize| i.rgba[(y * w + x) * 4 + 3];
            let [x, y] = i.hotspot.map(usize::from);
            assert!(alpha(x, y) > 100, "scale {scale}: {}", alpha(x, y));
            // nothing cut off at the right and bottom
            for k in 0..w { assert_eq!((alpha(w - 1, k), alpha(k, h - 1)), (0, 0), "{cursor:?} at {scale}"); }
        } }
    }
    /// For looking at it: writes the raw picture where POINTER_OUT says.
    #[test]
    fn write_it() {
        let Ok(to) = std::env::var("POINTER_OUT") else { return };
        for s in [1.0, 1.5, 8.0] { std::fs::write(format!("{to}/pointer-{s}.rgba"), draw((SIZE * s) as usize, s)).unwrap(); }
        for n in [36, 45, 54, 63, 72, 108, 144] { std::fs::write(format!("{to}/pointer2-{n}.rgba"), shrink(n)).unwrap(); }
    }
}
