//! The startup screen: the picture fades in from black over drifting smoke, stays, and dissolves
//! into the menu while the smoke sweeps up. A click or key goes on to the menu right away.
use eframe::egui::{self, Color32, Mesh, Pos2, Rect, TextureHandle, Vec2, pos2, vec2};

const FADE_IN: f32 = 1.0;
const STAY: f32 = 1.0;
const FADE_OUT: f32 = 1.1;

pub struct Intro {
    picture: TextureHandle,
    puff: TextureHandle,
    /// When it became visible. The very first frame is slow and doesn't count.
    start: Option<f64>,
    frames: u32,
    /// When it starts to dissolve, in seconds after `start`.
    leave: f32,
    /// Whether the menu behind it can be seen well enough.
    pub parting: bool,
}

impl Intro {
    pub fn new(ctx: &egui::Context, picture: egui::ColorImage) -> Intro {
        Intro {
            picture: ctx.load_texture("intro", picture, Default::default()),
            puff: ctx.load_texture("puff", puff(), Default::default()),
            start: None, frames: 0, leave: FADE_IN + STAY, parting: false,
        }
    }

    /// Draws over the whole window. False once it is over.
    pub fn show(&mut self, ctx: &egui::Context) -> bool {
        let now = ctx.input(|i| i.time);
        self.frames += 1;
        if self.frames == 3 { self.start = Some(now); }
        let t = self.start.map_or(0.0, |s| (now - s) as f32);
        let go_on = ctx.input(|i| i.pointer.any_pressed() || i.events.iter().any(|e| matches!(e, egui::Event::Key { pressed: true, .. })));
        if go_on && t < self.leave { self.leave = t; }
        let out = ((t - self.leave) / FADE_OUT).max(0.0);
        self.parting = out > 0.55;
        if out >= 1.0 { return false; }
        ctx.request_repaint();

        let all = ctx.content_rect();
        // Only keeps clicks from the menu. An area itself fades in, so the menu would show through.
        let area = egui::Area::new(egui::Id::unique("intro")).order(egui::Order::Foreground).fixed_pos(all.min);
        let layer = area.layer();
        area.show(ctx, |ui| ui.allocate_rect(all, egui::Sense::click()));
        let p = ctx.layer_painter(layer);
        let shown = smooth(t / FADE_IN);
        p.rect_filled(all, 0.0, Color32::BLACK.gamma_multiply(1.0 - smooth(out * 1.6)));
        let zoomed = Rect::from_center_size(all.center(), all.size() * (1.0 + 0.12 * out * out));
        p.image(self.picture.id(), zoomed, Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)), Color32::from_white_alpha((255.0 * shown * (1.0 - smooth(out * 1.25))) as u8));
        p.add(smoke(self.puff.id(), all, t, shown, out));
        true
    }
}

fn smooth(x: f32) -> f32 { let x = x.clamp(0.0, 1.0); x * x * (3.0 - 2.0 * x) }

/// A fixed "random" number from 0 to 1.
fn chance(n: u32, salt: u32) -> f32 {
    let mut h = n.wrapping_mul(0x9e37_79b1) ^ salt.wrapping_mul(0x85eb_ca77);
    h = (h ^ (h >> 15)).wrapping_mul(0x2c1b_3c6d);
    h = (h ^ (h >> 12)).wrapping_mul(0x297a_2d39);
    (h ^ (h >> 15)) as f32 / u32::MAX as f32
}

/// Puffs that rise from below the window, turn, grow and thin out, each on its own clock.
fn smoke(texture: egui::TextureId, all: Rect, t: f32, shown: f32, out: f32) -> Mesh {
    let mut mesh = Mesh::with_texture(texture);
    let (w, h) = (all.width(), all.height());
    let sweep = smooth(out);
    for n in 0..90 {
        let c = |salt| chance(n, salt);
        let haze = n < 30; // wide and slow, behind the smaller wisps
        let life = if haze { 7.0 + 4.0 * c(1) } else { 3.5 + 3.0 * c(1) };
        let age = (t / life + c(2)).fract();
        let rise = if haze { 0.22 } else { 0.42 } * (0.6 + 0.8 * c(3));
        let size = w.max(h) * if haze { 0.34 + 0.2 * c(4) } else { 0.12 + 0.12 * c(4) } * (0.7 + 0.7 * age + 0.8 * sweep);
        let drift = (c(5) - 0.5) * 0.25 * age + 0.03 * (t * (0.4 + 0.5 * c(6)) + 6.3 * c(7)).sin();
        let at = pos2(
            all.left() + w * (1.1 * c(8) - 0.05 + drift),
            all.bottom() + h * (0.08 - rise * age - sweep * (0.5 + 0.7 * c(9))),
        );
        // Appears and goes gently; at the end it swells once and clears.
        let strength = (std::f32::consts::PI * age).sin() * shown * (1.0 + 0.25 * (std::f32::consts::PI * out).sin()) * (1.0 - smooth((out - 0.35) / 0.65));
        let strength = strength * if haze { 0.20 } else { 0.24 };
        let (r, g, b) = if c(10) < 0.3 { (205.0, 178.0, 30.0) } else { (104.0, 93.0, 26.0) };
        // Between light and paint: glows on black, but still veils the picture.
        let color = Color32::from_rgba_premultiplied((r * strength) as u8, (g * strength) as u8, (b * strength) as u8, (170.0 * strength) as u8);
        let turn = 6.3 * c(11) + (c(12) - 0.5) * 0.5 * t;
        quad(&mut mesh, at, vec2(size * 1.25, size), turn, color);
    }
    mesh
}

fn quad(mesh: &mut Mesh, at: Pos2, size: Vec2, turn: f32, color: Color32) {
    let first = mesh.vertices.len() as u32;
    let rot = egui::emath::Rot2::from_angle(turn);
    for (x, y) in [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)] {
        mesh.vertices.push(egui::epaint::Vertex { pos: at + rot * vec2((x - 0.5) * size.x, (y - 0.5) * size.y), uv: pos2(x, y), color });
    }
    mesh.indices.extend([0, 1, 2, 0, 2, 3].map(|i| first + i));
}

/// One soft, uneven cloud.
fn puff() -> egui::ColorImage {
    const N: usize = 192;
    let corner = |x: i32, y: i32, o: u32| chance((x + 1000 * y) as u32, 100 + o);
    let noise = |x: f32, y: f32, o: u32| {
        let (i, j) = (x.floor(), y.floor());
        let (u, v) = (smooth(x - i), smooth(y - j));
        let (i, j) = (i as i32, j as i32);
        let row = |j| corner(i, j, o) * (1.0 - u) + corner(i + 1, j, o) * u;
        row(j) * (1.0 - v) + row(j + 1) * v
    };
    let mut rgba = Vec::with_capacity(N * N * 4);
    for y in 0..N { for x in 0..N {
        let (x, y) = (x as f32 / N as f32, y as f32 / N as f32);
        let bend = noise(x * 3.0, y * 3.0, 9) * 0.35;
        let cloud: f32 = (0..5).map(|o| { let f = 3.0 * (1 << o) as f32; noise((x + bend) * f, (y + bend) * f, o) * 0.5f32.powi(o as i32 + 1) }).sum();
        let from_center = vec2(x - 0.5, y - 0.5).length() * 2.0;
        let a = smooth(1.0 - from_center) * smooth((cloud - 0.22) / 0.55);
        rgba.extend([255, 255, 255, (255.0 * a) as u8]);
    } }
    egui::ColorImage::from_rgba_unmultiplied([N, N], &rgba)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_puff_ends_before_its_edge() {
        let p = puff();
        let [w, h] = p.resolution();
        for i in 0..w { for c in [p[(i, 0)], p[(i, h - 1)], p[(0, i)], p[(w - 1, i)]] { assert!(c.a() < 3); } }
        assert!((0..w).any(|x| (0..h).any(|y| p[(x, y)].a() > 120)));
    }
}
