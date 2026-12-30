//! The window: a menu of every repo with its install, open, update and remove buttons.
use crate::catalog::{self, Plan, Repo};
use crate::fonts::{Font, Fonts, SCALES};
use crate::install::{self, Installed};
use crate::intro::Intro;
use crate::motion;
use crate::pointer::{Cursor, Pointer};
use crate::update::{self, Updater};
use crate::window::Window;
use eframe::egui::{self, Color32, RichText};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

// Black and yellow, as the wasp in the logo.
const BG: Color32 = Color32::BLACK;
const CARD: Color32 = Color32::from_rgb(0x16, 0x15, 0x0e);
const EDGE: Color32 = Color32::from_rgb(0x3a, 0x36, 0x1c);
const YELLOW: Color32 = Color32::from_rgb(0xf2, 0xdf, 0x3a);
/// Dark enough for light text on it.
const GOLD: Color32 = Color32::from_rgb(0x72, 0x67, 0x12);
const TEXT: Color32 = Color32::from_rgb(0xf5, 0xf3, 0xe6);
const SOFT: Color32 = Color32::from_rgb(0xb9, 0xb5, 0x9e);
const GOOD: Color32 = Color32::from_rgb(0xc4, 0xb8, 0x4e);
const BAD: Color32 = Color32::from_rgb(0xff, 0x8a, 0x80);

const MEME: &[u8] = include_bytes!("../assets/stingaling.png");

enum Job { Waiting, Working(String, Option<f32>), Failed(String) }

#[derive(Default)]
struct State {
    repos: Vec<Repo>,
    installed: HashMap<String, Installed>,
    jobs: HashMap<String, Job>,
    loading: bool,
    /// When the list came from GitHub.
    checked: Option<SystemTime>,
    error: Option<String>,
}
impl State {
    fn busy(&self, name: &str) -> bool { matches!(self.jobs.get(name), Some(Job::Waiting | Job::Working(..))) }
    /// Not installed yet, or an update is out.
    fn wanted(&self, r: &Repo) -> bool { !self.busy(&r.name) && self.installed.get(&r.name).is_none_or(|i| i.version != r.latest()) }
}

enum Do { Install(Vec<Repo>), Open(String, Installed), Remove(String) }

pub struct App {
    st: Arc<Mutex<State>>,
    ctx: egui::Context,
    /// The repo whose Remove button was pressed once.
    confirm: Option<String>,
    logo: egui::TextureHandle,
    updater: Updater,
    fonts: Fonts,
    /// Whether the settings are showing.
    settings: bool,
    /// The picture hidden behind the logo, while it is showing.
    surprise: Option<egui::TextureHandle>,
    glide: motion::Glide,
    entrance: motion::Entrance,
    pointer: Pointer,
    window: Window,
    /// The startup screen, until it is over.
    intro: Option<Intro>,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>) -> App {
        style(&cc.egui_ctx);
        let fonts = Fonts::load();
        fonts.apply(&cc.egui_ctx);
        motion::set(&cc.egui_ctx, fonts.animations);
        cc.egui_ctx.set_zoom_factor(fonts.scale);
        let options = egui::TextureOptions { mipmap_mode: Some(egui::TextureFilter::Linear), ..egui::TextureOptions::LINEAR };
        let intro = (!fonts.skip_intro).then(|| Intro::new(&cc.egui_ctx, picture(MEME)));
        let app = App { intro, window: Window::open(cc, fonts.window), fonts, settings: false, surprise: None, glide: Default::default(), entrance: Default::default(), pointer: Default::default(), st: Default::default(), ctx: cc.egui_ctx.clone(), confirm: None, logo: cc.egui_ctx.load_texture("logo", picture(include_bytes!("../assets/icon.png")), options),
            updater: { let ctx = cc.egui_ctx.clone(); Updater::new(move || ctx.request_repaint()) } };
        app.load(true);
        app
    }

    fn keep_window(&mut self, size: crate::window::Place) { self.fonts.window = Some(size); self.fonts.save(); }

    /// Asks GitHub for the list, unless a saved one is fine and new enough. Only at a start and for the Refresh button, never by itself.
    fn load(&self, saved_is_fine: bool) {
        self.updater.check();
        let (st, ctx) = (self.st.clone(), self.ctx.clone());
        { let mut s = st.lock().unwrap(); s.loading = true; s.error = None; }
        std::thread::spawn(move || {
            let saved = if saved_is_fine && install::is_fresh(install::list_time()) { install::saved_list() } else { Vec::new() };
            let (repos, error) = if !saved.is_empty() { (saved, None) } else { match catalog::fetch() {
                Ok(r) => { install::save_list(&r); (r, None) }
                Err(e) => {
                    let old = install::saved_list();
                    let note = if old.is_empty() { "" } else { " This is the list from last time." };
                    (old, Some(format!("Couldn't load the list: {e}.{note}")))
                }
            } };
            let found: Vec<_> = repos.iter().map(|r| (r.name.clone(), install::installed(r))).collect();
            let mut s = st.lock().unwrap();
            for (name, i) in found {
                if s.busy(&name) { continue; }
                match i { Some(i) => s.installed.insert(name, i), None => s.installed.remove(&name) };
            }
            s.jobs.retain(|_, j| !matches!(j, Job::Failed(_)));
            s.repos = repos; s.error = error; s.loading = false; s.checked = install::list_time();
            drop(s);
            ctx.request_repaint();
        });
    }

    fn act(&mut self, d: Do) {
        let (st, ctx) = (self.st.clone(), self.ctx.clone());
        let set = move |name: &str, j: Option<Job>| {
            let mut s = st.lock().unwrap();
            match j { Some(j) => s.jobs.insert(name.into(), j), None => s.jobs.remove(name) };
            drop(s);
            ctx.request_repaint();
        };
        self.confirm = None;
        match d {
            Do::Install(repos) => {
                for r in &repos { set(&r.name, Some(Job::Waiting)); }
                let st = self.st.clone();
                std::thread::spawn(move || for r in repos {
                    let done = install::install(&r, &|what, how_far| set(&r.name, Some(Job::Working(what.into(), how_far))));
                    match done {
                        Ok(i) => { st.lock().unwrap().installed.insert(r.name.clone(), i); set(&r.name, None); }
                        Err(e) => set(&r.name, Some(Job::Failed(format!("Install failed: {e}.")))),
                    }
                });
            }
            Do::Open(name, i) => set(&name, install::open(&name, &i).err().map(|e| Job::Failed(format!("{name} {e}.")))),
            Do::Remove(name) => {
                set(&name, Some(Job::Working("Removing".into(), None)));
                let st = self.st.clone();
                std::thread::spawn(move || match install::remove(&name) {
                    Ok(()) => { st.lock().unwrap().installed.remove(&name); set(&name, None); }
                    Err(e) => set(&name, Some(Job::Failed(format!("Not removed: {e}.")))),
                });
            }
        }
    }
}

impl eframe::App for App {
    fn on_exit(&mut self) { if let Some(size) = self.window.at_exit() { self.keep_window(size); } }
    fn raw_input_hook(&mut self, ctx: &egui::Context, input: &mut egui::RawInput) { self.glide.wheel(ctx, input); }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.fonts.keep_scale(ui.ctx());
        if let Some(size) = self.window.changed(ui.ctx()) { self.keep_window(size); }
        self.pointer.show(ui.ctx(), self.fonts.cursor);
        let shared = self.st.clone();
        let s = shared.lock().unwrap();
        let (mut todo, mut refresh) = (None, false);
        egui::Panel::top("top").frame(egui::Frame::new().fill(BG).inner_margin(egui::Margin::symmetric(24, 18))).show_separator_line(false).show(ui, |ui| {
            let narrow = ui.available_width() < 880.0; // the line under the name needs its space
            let mut buttons = |ui: &mut egui::Ui| {
                let new: Vec<Repo> = s.repos.iter().filter(|r| s.wanted(r)).cloned().collect();
                let updates_only = !new.is_empty() && new.iter().all(|r| s.installed.contains_key(&r.name));
                if ui.add_enabled(!new.is_empty(), main_button(if updates_only { "Update all" } else { "Install all" })).clicked() { todo = Some(Do::Install(new)); }
                if ui.add_enabled(!s.loading, quiet_button("Refresh")).clicked() { refresh = true; }
                if ui.add(quiet_button("Open folder")).on_hover_text(install::root().display().to_string()).clicked() { install::open_folder(&install::root()); }
            };
            ui.horizontal(|ui| {
                if ui.add(egui::Image::new(&self.logo).fit_to_exact_size(egui::vec2(48.0, 48.0)).sense(egui::Sense::click())).clicked() {
                    self.surprise = Some(ui.ctx().load_texture("surprise", picture(MEME), Default::default()));
                }
                ui.add_space(6.0);
                ui.vertical(|ui| {
                    ui.label(title("Slop Jamz", 32.0).color(YELLOW));
                    let n = s.repos.len();
                    let line = if s.loading { "Checking GitHub…".into() } else { format!("{n} {}, {} installed", if n == 1 { "repo" } else { "repos" }, s.repos.iter().filter(|r| s.installed.contains_key(&r.name)).count()) };
                    let age = s.checked.filter(|_| !s.loading).map(|at| { ui.ctx().request_repaint_after(Duration::from_secs(30)); format!(", {}", ago(at)) }).unwrap_or_default();
                    ui.label(RichText::new(line + &age).color(SOFT));
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    self.settings(ui);
                    if !narrow { buttons(ui); }
                });
            });
            if narrow { ui.add_space(6.0); ui.horizontal_wrapped(buttons); }
        });
        egui::CentralPanel::default().frame(egui::Frame::new().fill(BG)).show(ui, |ui| {
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                egui::Frame::new().inner_margin(egui::Margin { left: 24, right: 24, top: 0, bottom: 24 }).show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 10.0;
                    if !matches!(self.updater.state(), update::State::Idle) { motion::listed(ui, "/update", None, |ui| self.update_card(ui, s.repos.iter().any(|r| s.busy(&r.name)))); }
                    if let Some(e) = &s.error { ui.label(RichText::new(e).color(BAD)); }
                    if s.repos.is_empty() && !s.loading && s.error.is_none() { ui.label(RichText::new("No public repos in Slop-Jamz yet. New ones show up here by themselves.").color(SOFT)); }
                    self.entrance.update(ui.ctx(), !s.repos.is_empty() && self.intro.as_ref().is_none_or(|i| i.parting), s.repos.len());
                    for (n, r) in s.repos.iter().enumerate() {
                        let first = self.entrance.card(ui.ctx(), n);
                        motion::listed(ui, &r.name, first, |ui| if let Some(d) = self.card(ui, &s, r) { todo = Some(d); });
                    }
                });
            });
        });
        drop(s);
        self.show_surprise(ui.ctx());
        if self.intro.as_mut().is_some_and(|i| !i.show(ui.ctx())) { self.intro = None; }
        if refresh { self.load(false); }
        if let Some(d) = todo { self.act(d); }
    }
}

/// How long ago the list came from GitHub.
fn ago(at: SystemTime) -> String {
    let minutes = at.elapsed().unwrap_or_default().as_secs() / 60;
    let some = |n: u64, what: &str| format!("checked {n} {what}{} ago", if n == 1 { "" } else { "s" });
    match minutes { 0 => "checked just now".into(), 1..60 => some(minutes, "minute"), 60..1440 => some(minutes / 60, "hour"), _ => some(minutes / 1440, "day") }
}

#[cfg(test)]
#[test]
fn says_how_long_ago() {
    for (minutes, text) in [(0, "just now"), (1, "1 minute ago"), (59, "59 minutes ago"), (60, "1 hour ago"), (150, "2 hours ago"), (1440, "1 day ago"), (5000, "3 days ago")] {
        assert_eq!(ago(SystemTime::now() - Duration::from_secs(minutes * 60)), format!("checked {text}"));
    }
}

impl App {
    /// Stretches the picture over the whole window until a click or Esc.
    fn show_surprise(&mut self, ctx: &egui::Context) {
        let Some(t) = &self.surprise else { return };
        let all = ctx.content_rect();
        let click = egui::Area::new(egui::Id::unique("surprise")).order(egui::Order::Foreground).fade_in(false).fixed_pos(all.min).show(ctx, |ui| {
            ui.add(egui::Image::new(t).alt_text("When she touch yo stingaling").maintain_aspect_ratio(false).fit_to_exact_size(all.size()).sense(egui::Sense::click())).clicked()
        }).inner;
        if click || ctx.input(|i| i.key_pressed(egui::Key::Escape)) { self.surprise = None; }
    }

    /// The cog in the corner and the menu it opens.
    fn settings(&mut self, ui: &mut egui::Ui) {
        let cog = ui.add(egui::Button::new("").min_size(egui::vec2(40.0, 34.0))).on_hover_text("Settings");
        let t = motion::open(ui.ctx(), egui::Id::unique("settings open"), self.settings, 0.22);
        // drawn, as the fonts to choose from have no cog
        let (p, c) = (ui.painter(), cog.rect.center());
        for i in 0..8 {
            let d = egui::Vec2::angled((i as f32 / 8.0 + t / 4.0) * std::f32::consts::TAU);
            p.line_segment([c + d * 5.0, c + d * 9.5], egui::Stroke::new(3.6, TEXT));
        }
        p.circle_filled(c, 7.0, TEXT);
        p.circle_filled(c, 3.0, ui.style().interact(&cog).weak_bg_fill);
        cog.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Settings"));
        if cog.clicked() {
            self.settings = !self.settings;
            self.fonts = Fonts::load(); // a Papyrus file may have been added
            self.fonts.apply(ui.ctx());
        }
        if !self.settings && t == 0.0 { return; }
        let picking = egui::Popup::is_any_open(ui.ctx()); // one of the dropdowns
        // What fits below the cog, so that the menu doesn't cover it; it scrolls if that is too little.
        let height = (ui.ctx().content_rect().bottom() - cog.rect.bottom() - 50.0).max(150.0);
        // Not an egui menu: those are on the same layer as the dropdowns and end up covering them.
        let menu = egui::Area::new(egui::Id::unique("settings")).order(egui::Order::Middle).fade_in(false).pivot(egui::Align2::RIGHT_TOP).fixed_pos(cog.rect.right_bottom() + egui::vec2(0.0, 6.0));
        let shown = menu.show(ui.ctx(), |ui| motion::part(ui, t, egui::vec2(0.0, -18.0), |ui| {
            if !self.settings { ui.visuals_mut().disabled_alpha = 1.0; ui.disable(); } // on its way out
            egui::Frame::popup(ui.style()).inner_margin(16.0).show(ui, |ui| egui::ScrollArea::vertical().max_height(height).min_scrolled_height(height).show(ui, |ui| {
                ui.set_width(280.0);
                ui.spacing_mut().item_spacing.y = 10.0;
                ui.label(title("Settings", 21.0).color(YELLOW));
                let now = self.fonts.current();
                let name = |f: Font| RichText::new(f.name()).font(egui::FontId::new(17.0, f.family()));
                choice(ui, "Font", name(now), |ui| for f in Font::ALL {
                    if ui.add_enabled(self.fonts.available(f), egui::Button::selectable(f == now, name(f))).clicked() { self.fonts.choose(f, ui.ctx()); }
                });
                if !self.fonts.available(Font::Papyrus) { ui.label(RichText::new("To use Papyrus, install it or put your Papyrus .ttf file next to the dashboard.").color(SOFT)); }
                let percent = |s: f32| RichText::new(format!("{:.0}%", s * 100.0));
                choice(ui, "Size", percent(self.fonts.scale), |ui| for s in SCALES {
                    if ui.add(egui::Button::selectable(s == self.fonts.scale, percent(s))).clicked() { ui.ctx().set_zoom_factor(s); }
                });
                choice(ui, "Cursor", RichText::new(self.fonts.cursor.name()), |ui| for c in Cursor::ALL {
                    if ui.add(egui::Button::selectable(c == self.fonts.cursor, c.name())).clicked() { self.fonts.cursor = c; self.fonts.save(); ui.ctx().request_repaint(); }
                });
                if ui.checkbox(&mut self.fonts.skip_intro, "Skip the startup screen").changed() { self.fonts.save(); }
                if ui.checkbox(&mut self.fonts.animations, "Menu and scroll animations").changed() { self.fonts.save(); motion::set(ui.ctx(), self.fonts.animations); }
                ui.separator();
                ui.label(RichText::new(format!("Dashboard version {}", update::VERSION)).color(SOFT));
            }))
        }));
        let left = shown.response.clicked_elsewhere() && !cog.clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape));
        if left && !picking { self.settings = false; }
    }

    /// Offers a new version of the dashboard. Waits for installs, as updating restarts it.
    fn update_card(&mut self, ui: &mut egui::Ui, busy: bool) {
        use update::State::*;
        let state = self.updater.state();
        if matches!(state, Idle) { return; }
        egui::Frame::new().fill(CARD).stroke(egui::Stroke::new(1.0, YELLOW)).corner_radius(10.0).inner_margin(16.0).show(ui, |ui| {
            ui.set_width(ui.available_width());
            match state {
                Idle => {}
                Available(i) | Failed(i, _) if busy => { ui.label(format!("Dashboard {} is available. You can update when the installs are done.", i.version)); }
                Available(ref i) | Failed(ref i, _) => {
                    ui.horizontal(|ui| ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.add(main_button(if matches!(state, Failed(..)) { "Try again" } else { "Update dashboard" })).clicked() { self.updater.download(i.clone()); }
                        ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                            ui.label(title(&format!("Dashboard {} is available", i.version), 21.0).color(TEXT));
                            ui.label(RichText::new(format!("You have {}. {} download, then it restarts.", update::VERSION, size(i.size))).color(SOFT));
                        });
                    }));
                    if let Failed(_, e) = &state { ui.label(RichText::new(format!("Update failed: {e}.")).color(BAD)); }
                    if !i.notes.trim().is_empty() { ui.label(RichText::new(i.notes.trim()).color(SOFT)); }
                }
                Downloading(f) => { ui.add(progress(f, "Updating the dashboard")); }
                Ready(i) => if busy { ui.label("The update is ready. The dashboard restarts when the installs are done."); } else { self.updater.install_and_restart(i) },
            }
        });
    }

    fn card(&mut self, ui: &mut egui::Ui, s: &State, r: &Repo) -> Option<Do> {
        let mut todo = None;
        let (plan, have, latest) = (r.plan(), s.installed.get(&r.name), r.latest());
        let update = have.is_some_and(|i| i.version != latest);
        egui::Frame::new().fill(CARD).stroke(egui::Stroke::new(1.0, EDGE)).corner_radius(10.0).inner_margin(16.0).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.push_id(&r.name, |ui| {
                ui.horizontal(|ui| {
                    // buttons first, so long names wrap instead of pushing them out
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if !s.busy(&r.name) {
                            if have.is_none() || update {
                                let label = match (&plan, update) { (_, true) => "Update", (Plan::Source, _) => "Get source", _ => "Install" };
                                if ui.add(main_button(label)).clicked() { todo = Some(Do::Install(vec![r.clone()])); }
                            }
                            if let Some(i) = have {
                                let label = match &i.launch { None => "Open folder", Some(l) if catalog::is_installer(l) => "Run installer", _ => "Open" };
                                let b = if update { quiet_button(label) } else { main_button(label) };
                                if ui.add(b).clicked() { todo = Some(Do::Open(r.name.clone(), i.clone())); }
                            }
                        }
                        ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                            ui.spacing_mut().item_spacing.y = 3.0;
                            ui.label(title(&r.name, 21.0).color(TEXT));
                            if let Some(d) = r.description.as_deref().filter(|d| !d.is_empty()) { ui.label(RichText::new(d).color(SOFT)); }
                            let (line, color) = match have {
                                Some(i) if i.source => (if update { "Source code, newer version available".into() } else { "Source code, up to date".to_string() }, if update { YELLOW } else { GOOD }),
                                Some(i) if update => (format!("{} installed, {latest} available", i.version), YELLOW),
                                Some(i) => (format!("{} installed, up to date", i.version), GOOD),
                                None => (about(r, &plan), SOFT),
                            };
                            ui.label(RichText::new(line).color(color));
                        });
                    });
                });
                match s.jobs.get(&r.name) {
                    Some(Job::Waiting) => { ui.label(RichText::new("Waiting its turn").color(SOFT)); }
                    Some(Job::Working(what, Some(f))) => { ui.add(progress(*f, what)); }
                    Some(Job::Working(what, None)) => { ui.horizontal(|ui| { ui.spinner(); ui.label(what); }); }
                    Some(Job::Failed(e)) => { ui.label(RichText::new(e).color(BAD)); }
                    None => {}
                }
                ui.horizontal(|ui| {
                    ui.hyperlink_to("GitHub", &r.html_url);
                    if have.is_some() && !s.busy(&r.name) {
                        ui.add_space(8.0);
                        let ask = self.confirm.as_ref() == Some(&r.name);
                        let t = motion::open(ui.ctx(), ui.scope_id().with("ask"), ask, 0.25);
                        // the question comes in from the right, and "Remove" back from the left
                        motion::part(ui, if ask { t } else { 1.0 - t }, egui::vec2(if ask { 28.0 } else { -14.0 }, 0.0), |ui| if ask {
                            ui.label(RichText::new("Move its folder to the Recycle Bin?").color(SOFT));
                            if ui.link(RichText::new("Yes, remove").color(BAD)).clicked() { todo = Some(Do::Remove(r.name.clone())); }
                            if ui.link("Keep").clicked() { self.confirm = None; }
                        } else if ui.link("Remove").clicked() { self.confirm = Some(r.name.clone()); });
                    }
                });
                if let Plan::App(rel, _) | Plan::Files(rel) = &plan {
                    if let Some(b) = rel.body.as_deref().map(str::trim).filter(|b| !b.is_empty()) {
                        egui::CollapsingHeader::new(format!("What's new in {}", rel.tag_name)).show(ui, |ui| ui.label(RichText::new(b).color(SOFT)));
                    }
                }
            });
        });
        todo
    }
}

fn about(r: &Repo, plan: &Plan) -> String {
    let day = |d: &Option<String>| d.as_deref().and_then(|d| d.get(..10)).unwrap_or("").to_string();
    match plan {
        Plan::App(rel, a) => format!("{}, {}, {}", rel.tag_name, size(a.size), day(&rel.published_at)),
        Plan::Files(rel) => format!("{}, {}, {}", rel.tag_name, size(rel.assets.iter().filter(|a| !catalog::is_metadata(&a.name)).map(|a| a.size).sum()), day(&rel.published_at)),
        Plan::Source => format!("No release yet, source code only, {}", day(&r.pushed_at)),
    }
}

fn size(n: u64) -> String {
    if n < 1 << 20 { format!("{} KB", n.div_ceil(1024)) } else { format!("{:.1} MB", n as f64 / 1048576.0) }
}

/// A setting on one line: its name and a dropdown.
fn choice(ui: &mut egui::Ui, name: &str, now: RichText, list: impl FnOnce(&mut egui::Ui)) {
    ui.spacing_mut().interact_size.y = 34.0; // as high as the dropdown, to center the name
    ui.horizontal(|ui| {
        let label = ui.label(RichText::new(name).color(SOFT));
        ui.add_space(62.0 - label.rect.width());
        let id = ui.make_persistent_id(egui::IdSalt::new(name)); // as the dropdown makes its own
        let t = motion::open(ui.ctx(), id.with("open"), egui::ComboBox::is_open(ui.ctx(), id), 0.22);
        egui::ComboBox::from_id_salt(name).selected_text(now).width(ui.available_width()).height(320.0).show_ui(ui, |ui| motion::part(ui, t, egui::vec2(0.0, -14.0), list)).response.labelled_by(label.id);
    });
}

fn picture(png: &[u8]) -> egui::ColorImage {
    let p = eframe::icon_data::from_png_bytes(png).expect("a png");
    egui::ColorImage::from_rgba_unmultiplied([p.width as usize, p.height as usize], &p.rgba)
}

fn title(t: &str, size: f32) -> RichText { RichText::new(t).size(size) }
fn main_button(t: &str) -> egui::Button<'_> { egui::Button::new(title(t, 17.0).color(BG)).fill(YELLOW).min_size(egui::vec2(96.0, 34.0)) }
fn progress(f: f32, what: &str) -> egui::ProgressBar { egui::ProgressBar::new(f).fill(GOLD).text(RichText::new(format!("{what} {:.0}%", f * 100.0)).color(TEXT)) }
fn quiet_button(t: &str) -> egui::Button<'_> { egui::Button::new(RichText::new(t).color(TEXT)).min_size(egui::vec2(0.0, 34.0)) }

fn style(ctx: &egui::Context) {
    ctx.set_theme(egui::Theme::Dark);
    ctx.style_mut_of(egui::Theme::Dark, |s| {
        for f in s.text_styles.values_mut() { f.size = 16.0; }
        s.spacing.button_padding = egui::vec2(14.0, 6.0);
        let v = &mut s.visuals;
        v.panel_fill = BG;
        v.window_fill = CARD;
        v.extreme_bg_color = Color32::from_rgb(0x2a, 0x28, 0x1c);
        v.window_stroke.color = EDGE;
        v.selection.bg_fill = YELLOW;
        v.selection.stroke.color = BG;
        v.widgets.noninteractive.bg_stroke.color = EDGE;
        v.override_text_color = None;
        v.widgets.noninteractive.fg_stroke.color = TEXT;
        v.hyperlink_color = YELLOW;
        for (w, c) in [(&mut v.widgets.inactive, 0x2a281c), (&mut v.widgets.hovered, 0x3b3824), (&mut v.widgets.active, 0x504b2c)] {
            let c = Color32::from_rgb((c >> 16) as u8, (c >> 8) as u8, c as u8);
            w.weak_bg_fill = c; w.bg_fill = c; w.corner_radius = 8.0.into(); w.fg_stroke.color = TEXT;
        }
        v.widgets.hovered.bg_stroke = egui::Stroke::new(1.0, YELLOW);
        v.widgets.active.bg_stroke = egui::Stroke::new(1.0, YELLOW);
        v.widgets.open = v.widgets.active;
    });
}
