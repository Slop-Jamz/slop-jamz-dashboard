//! The window's animations. Off means egui's own animation time is 0; everything here goes by that.
use eframe::egui::{self, Id, Rect, Ui, Vec2, emath::TSTransform, vec2};

pub fn set(ctx: &egui::Context, on: bool) { ctx.all_styles_mut(|s| s.animation_time = if on { 0.2 } else { 0.0 }); }
fn on(ctx: &egui::Context) -> bool { ctx.global_style().animation_time > 0.0 }

/// Goes from 0 to 1 while `open` and back otherwise. Call it in every frame, also when closed.
pub fn open(ctx: &egui::Context, id: Id, open: bool, seconds: f32) -> f32 {
    if !on(ctx) {
        ctx.animate_bool_with_time(id, open, 0.0); // so that it doesn't play when turned on again
        return if open { 1.0 } else { 0.0 };
    }
    ctx.animate_bool_with_time_and_easing(id, open, seconds, egui::emath::easing::cubic_out)
}

/// Shows something `t` of the way in: faded, and moved by `away` at 0. Clicks go to where it ends up.
pub fn part<R>(ui: &mut Ui, t: f32, away: Vec2, add: impl FnOnce(&mut Ui) -> R) -> egui::InnerResponse<R> {
    ui.with_visual_transform(TSTransform::from_translation(away * (1.0 - t)), |ui| { ui.multiply_opacity(t); add(ui) })
}

/// The list's first appearance: one card after the other rises, and a golden shine runs over it.
#[derive(Default)]
pub struct Entrance { start: Option<f64>, over: bool }

impl Entrance {
    const NEXT: f32 = 0.18;
    const EACH: f32 = 1.0;

    /// Call in every frame; it starts once there is something to show and nothing in front of it.
    pub fn update(&mut self, ctx: &egui::Context, ready: bool, cards: usize) {
        if self.over { return; }
        let now = ctx.input(|i| i.time);
        if ready && self.start.is_none() { self.start = Some(now); }
        let Some(start) = self.start else { return };
        self.over = !on(ctx) || (now - start) as f32 > Self::EACH + Self::NEXT * cards.min(12) as f32;
        ctx.request_repaint();
    }

    /// How far card `n` is, from 0 to 1. None when all of it is over.
    pub fn card(&self, ctx: &egui::Context, n: usize) -> Option<f32> {
        if self.over || !on(ctx) { return None; }
        let since = self.start.map_or(0.0, |s| (ctx.input(|i| i.time) - s) as f32);
        Some(((since - Self::NEXT * n.min(12) as f32) / Self::EACH).clamp(0.0, 1.0))
    }
}

/// Card number so-and-so of the entrance, `p` of the way in.
fn enter(ui: &mut Ui, p: f32, add: impl FnOnce(&mut Ui)) -> Rect {
    let settled = 1.0 - (1.0 - p).powi(4); // quick at first, then a long soft landing
    let width = ui.available_width();
    // grows a little around its middle while it rises
    let size = 0.93 + 0.07 * settled;
    let center = ui.cursor().min.to_vec2() + vec2(width / 2.0, 60.0);
    let move_by = center * (1.0 - size) + vec2(0.0, 70.0 * (1.0 - settled));
    ui.with_visual_transform(TSTransform::new(move_by, size), |ui| {
        ui.multiply_opacity((p * 2.2).min(1.0));
        let card = ui.scope(add).response.rect;
        shine(ui, card, p);
        card
    }).inner
}

/// The edge lights up and fades, while a band of light crosses the card.
fn shine(ui: &Ui, card: Rect, p: f32) {
    let gold = |a: f32| egui::Color32::from_rgb(0xf2, 0xdf, 0x3a).gamma_multiply(a.clamp(0.0, 1.0));
    let glow = (std::f32::consts::PI * p.powf(0.7)).sin().max(0.0);
    let paint = ui.painter();
    paint.rect_stroke(card, 10.0, egui::Stroke::new(1.5, gold(0.9 * glow)), egui::StrokeKind::Inside);
    let half = card.width() * 0.22;
    let x = egui::lerp(card.left() - half..=card.right() + half + 60.0, p);
    let mut band = egui::Mesh::default();
    for (dx, a) in [(-half, 0.0), (0.0, 0.16 * glow), (half, 0.0)] {
        for (y, lean) in [(card.top() + 1.5, 30.0), (card.bottom() - 1.5, -30.0)] { band.colored_vertex(egui::pos2(x + dx + lean, y), gold(a).additive()); }
    }
    for i in [0, 2] { band.add_triangle(i, i + 1, i + 2); band.add_triangle(i + 1, i + 2, i + 3); }
    paint.with_clip_rect(card.shrink(1.5).intersect(ui.clip_rect())).add(band);
}

/// Something in the list, which glides in whenever it scrolls into view. `first` is its place in the entrance.
pub fn listed(ui: &mut Ui, name: &str, first: Option<f32>, add: impl FnOnce(&mut Ui)) {
    let id = Id::unique(("listed", name));
    let before: Option<Rect> = ui.data(|d| d.get_temp(id));
    let view = ui.clip_rect();
    let seen = before.is_some_and(|r| r.top() < view.bottom() - 12.0 && r.bottom() > view.top() + 12.0);
    let t = if on(ui.ctx()) { open(ui.ctx(), id, seen, 0.35) } else { 1.0 };
    let below = before.is_none_or(|r| r.center().y > view.center().y);
    let now = match first {
        Some(p) => enter(ui, p, add),
        None => part(ui, t, vec2(0.0, if below { 36.0 } else { -36.0 }), add).response.rect,
    };
    ui.data_mut(|d| d.insert_temp(id, now));
    if before.is_none() { ui.ctx().request_repaint(); }
}

/// Lets the mouse wheel glide: it starts softly and rolls out. Without animations it jumps at once.
#[derive(Default)]
pub struct Glide { left: f32, speed: f32, last: f64 }

impl Glide {
    pub fn wheel(&mut self, ctx: &egui::Context, input: &mut egui::RawInput) {
        let line = ctx.options(|o| o.input_options.line_scroll_speed);
        let mut wheel = None;
        input.events.retain(|e| match e {
            // with a key held it zooms or goes sideways, which is egui's to do
            egui::Event::MouseWheel { unit: egui::MouseWheelUnit::Line, delta, phase: egui::TouchPhase::Move, modifiers, .. } if modifiers.is_none() && delta.x == 0.0 => {
                if delta.y * self.left < 0.0 { (self.left, self.speed) = (0.0, 0.0); } // turned around
                self.left += delta.y * line;
                wheel = Some(e.clone());
                false
            }
            _ => true,
        });
        if self.left == 0.0 { return; }
        let now = input.time.unwrap_or(self.last + 1.0 / 60.0);
        let dt = (now - self.last).clamp(0.001, 0.034) as f32;
        self.last = now;
        let step = if on(ctx) { self.step(dt) } else { std::mem::take(&mut self.left) };
        if self.left != 0.0 { ctx.request_repaint(); } else { self.speed = 0.0; }
        // Small steps, as egui smooths larger ones once more.
        let n = (step.abs() / 7.0).ceil().max(1.0);
        for _ in 0..n as u32 {
            input.events.push(egui::Event::MouseWheel { unit: egui::MouseWheelUnit::Point, delta: vec2(0.0, step / n), phase: egui::TouchPhase::Move, source: egui::MouseWheelSource::Unknown, modifiers: egui::Modifiers::NONE });
        }
    }

    /// A spring that never overshoots.
    fn step(&mut self, dt: f32) -> f32 {
        const PULL: f32 = 14.0;
        let end = (-PULL * dt).exp();
        let c = self.speed - PULL * self.left;
        // `left` shrinks towards 0 while `speed` is how fast it does
        let left = (self.left - c * dt) * end;
        self.speed = (self.speed - PULL * c * dt) * end;
        let step = self.left - left;
        self.left = left;
        if left.abs() < 0.3 { self.left = 0.0; return step + left; }
        step
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_glide_goes_exactly_as_far_as_the_wheel_and_never_back() {
        for dt in [0.004, 0.0167, 0.034] {
            let mut g = Glide { left: 120.0, ..Default::default() };
            let (mut sum, mut steps, mut fastest) = (0.0, 0, 0.0f32);
            while g.left != 0.0 {
                let s = g.step(dt);
                assert!(s >= 0.0, "{s} at {steps}");
                sum += s; steps += 1; fastest = fastest.max(s / dt);
                assert!(steps < 1000);
            }
            assert!((sum - 120.0).abs() < 0.01, "{sum}");
            assert!((0.2..1.0).contains(&(steps as f32 * dt)), "{steps} steps of {dt}");
            assert!(fastest < 700.0, "{fastest}");
        }
    }

    #[test]
    fn cards_enter_one_after_the_other_and_only_once() {
        let run = |animations: bool, ready_at: usize| {
            let ctx = egui::Context::default();
            set(&ctx, animations);
            let mut e = Entrance::default();
            (0..200).map(|frame| {
                let mut at = vec![];
                let input = egui::RawInput { time: Some(50.0 + frame as f64 / 60.0), ..Default::default() };
                let _ = ctx.run_ui(input, |ui| { e.update(ui.ctx(), frame >= ready_at, 4); at = (0..4).map(|n| e.card(ui.ctx(), n)).collect(); });
                at
            }).collect::<Vec<Vec<Option<f32>>>>()
        };
        let seen = run(true, 30);
        assert!(seen[..30].iter().flatten().all(|p| *p == Some(0.0))); // waits
        for w in seen.windows(2) { for n in 0..4 { assert!(w[1][n].unwrap_or(1.0) >= w[0][n].unwrap_or(1.0)); } }
        assert!(seen[60].windows(2).all(|c| c[0] > c[1]), "{:?}", seen[60]);
        assert!(seen[199].iter().all(|p| p.is_none())); // and stays over
        assert!(run(false, 30).iter().flatten().all(|p| p.is_none()));
    }

    /// Where the list is after each frame, following one wheel movement of three notches.
    fn scrolled(animations: bool, turn_back: bool) -> Vec<f32> {
        let ctx = egui::Context::default();
        set(&ctx, animations);
        let (mut glide, mut at) = (Glide::default(), vec![]);
        for frame in 0..90 {
            let mut events = vec![];
            let turn = |y| egui::Event::MouseWheel { unit: egui::MouseWheelUnit::Line, delta: vec2(0.0, y), phase: egui::TouchPhase::Move, source: egui::MouseWheelSource::Unknown, modifiers: egui::Modifiers::NONE };
            if frame == 0 { events.push(egui::Event::PointerMoved(egui::pos2(300.0, 300.0))); }
            if frame == 5 { events.push(turn(-3.0)); }
            if frame == 12 && turn_back { events.push(turn(1.0)); }
            let mut input = egui::RawInput { screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(800.0, 600.0))), time: Some(100.0 + frame as f64 / 60.0), events, ..Default::default() };
            glide.wheel(&ctx, &mut input);
            let _ = ctx.run_ui(input, |ui| {
                let list = egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| for n in 0..9 {
                    listed(ui, &n.to_string(), None, |ui| { ui.allocate_space(vec2(700.0, 180.0)); });
                });
                at.push(list.state.unclamped_offset().y);
            });
        }
        at
    }
    #[test]
    fn the_list_glides_and_jumps_without_animations() {
        let glided = scrolled(true, false);
        assert!((glided[89] - 120.0).abs() < 1.0, "{glided:?}");
        assert!(glided.windows(2).all(|w| w[1] >= w[0]), "{glided:?}");
        assert!(glided.windows(2).filter(|w| w[1] > w[0]).count() > 15, "{glided:?}");
        let jumped = scrolled(false, false);
        assert!((jumped[89] - 120.0).abs() < 1.0, "{jumped:?}");
        assert!(jumped.windows(2).filter(|w| w[1] > w[0]).count() <= 2, "{jumped:?}");
        // turning the wheel back goes back at once instead of finishing the first way
        let back = scrolled(true, true);
        assert!(back[89] < back[12], "{back:?}");
    }
}
