//! The window: a menu of every repo with its install, open, update and remove buttons.
use crate::catalog::{self, Plan, Repo};
use crate::install::{self, Installed};
use crate::update::{self, Updater};
use eframe::egui::{self, Color32, RichText};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

const BG: Color32 = Color32::from_rgb(0x1b, 0x14, 0x19);
const CARD: Color32 = Color32::from_rgb(0x28, 0x1d, 0x25);
const JAM: Color32 = Color32::from_rgb(0xd4, 0x2c, 0x62);
const HONEY: Color32 = Color32::from_rgb(0xf7, 0xb9, 0x4a);
const TEXT: Color32 = Color32::from_rgb(0xf6, 0xec, 0xf0);
const SOFT: Color32 = Color32::from_rgb(0xbd, 0xa8, 0xb2);
const GOOD: Color32 = Color32::from_rgb(0x7f, 0xd8, 0xa4);
const BAD: Color32 = Color32::from_rgb(0xff, 0x8a, 0x80);

enum Job { Waiting, Working(String, Option<f32>), Failed(String) }

#[derive(Default)]
struct State {
    repos: Vec<Repo>,
    installed: HashMap<String, Installed>,
    jobs: HashMap<String, Job>,
    loading: bool,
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
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>) -> App {
        style(&cc.egui_ctx);
        let icon = eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png")).expect("icon");
        let img = egui::ColorImage::from_rgba_unmultiplied([icon.width as usize, icon.height as usize], &icon.rgba);
        let options = egui::TextureOptions { mipmap_mode: Some(egui::TextureFilter::Linear), ..egui::TextureOptions::LINEAR };
        let app = App { st: Default::default(), ctx: cc.egui_ctx.clone(), confirm: None, logo: cc.egui_ctx.load_texture("logo", img, options),
            updater: { let ctx = cc.egui_ctx.clone(); Updater::new(move || ctx.request_repaint()) } };
        app.refresh();
        app
    }

    fn refresh(&self) {
        self.updater.check();
        let (st, ctx) = (self.st.clone(), self.ctx.clone());
        { let mut s = st.lock().unwrap(); s.loading = true; s.error = None; }
        std::thread::spawn(move || {
            let (repos, error) = match catalog::fetch() {
                Ok(r) => { install::save_list(&r); (r, None) }
                Err(e) => {
                    let old = install::saved_list();
                    let note = if old.is_empty() { "" } else { " This is the list from last time." };
                    (old, Some(format!("Couldn't load the list: {e}.{note}")))
                }
            };
            let found: Vec<_> = repos.iter().map(|r| (r.name.clone(), install::installed(r))).collect();
            let mut s = st.lock().unwrap();
            for (name, i) in found {
                if s.busy(&name) { continue; }
                match i { Some(i) => s.installed.insert(name, i), None => s.installed.remove(&name) };
            }
            s.jobs.retain(|_, j| !matches!(j, Job::Failed(_)));
            s.repos = repos; s.error = error; s.loading = false;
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
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let shared = self.st.clone();
        let s = shared.lock().unwrap();
        let (mut todo, mut refresh) = (None, false);
        egui::Panel::top("top").frame(egui::Frame::new().fill(BG).inner_margin(egui::Margin::symmetric(24, 18))).show_separator_line(false).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.add(egui::Image::new(&self.logo).fit_to_exact_size(egui::vec2(48.0, 48.0)));
                ui.add_space(6.0);
                ui.vertical(|ui| {
                    ui.label(title("Slop Jamz", 32.0).color(TEXT));
                    let n = s.repos.len();
                    let line = if s.loading { "Checking GitHub…".into() } else { format!("{n} {}, {} installed", if n == 1 { "repo" } else { "repos" }, s.repos.iter().filter(|r| s.installed.contains_key(&r.name)).count()) };
                    ui.label(RichText::new(line).color(SOFT)).on_hover_text(format!("Dashboard version {}", update::VERSION));
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let new: Vec<Repo> = s.repos.iter().filter(|r| s.wanted(r)).cloned().collect();
                    let updates_only = !new.is_empty() && new.iter().all(|r| s.installed.contains_key(&r.name));
                    if ui.add_enabled(!new.is_empty(), main_button(if updates_only { "Update all" } else { "Install all" })).clicked() { todo = Some(Do::Install(new)); }
                    if ui.add_enabled(!s.loading, quiet_button("Refresh")).clicked() { refresh = true; }
                    if ui.add(quiet_button("Open folder")).on_hover_text(install::root().display().to_string()).clicked() { install::open_folder(&install::root()); }
                });
            });
        });
        egui::CentralPanel::default().frame(egui::Frame::new().fill(BG)).show(ui, |ui| {
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                egui::Frame::new().inner_margin(egui::Margin { left: 24, right: 24, top: 0, bottom: 24 }).show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 10.0;
                    self.update_card(ui, s.repos.iter().any(|r| s.busy(&r.name)));
                    if let Some(e) = &s.error { ui.label(RichText::new(e).color(BAD)); }
                    if s.repos.is_empty() && !s.loading && s.error.is_none() { ui.label(RichText::new("No public repos in Slop-Jamz yet. New ones show up here by themselves.").color(SOFT)); }
                    for r in &s.repos {
                        if let Some(d) = self.card(ui, &s, r) { todo = Some(d); }
                    }
                    // the font's license has to come with every copy
                    egui::CollapsingHeader::new(RichText::new("Font license").color(SOFT)).show(ui, |ui| ui.label(RichText::new(include_str!("../assets/macondo/OFL.txt")).color(SOFT)));
                });
            });
        });
        drop(s);
        if refresh { self.refresh(); }
        if let Some(d) = todo { self.act(d); }
    }
}

impl App {
    /// Offers a new version of the dashboard. Waits for installs, as updating restarts it.
    fn update_card(&mut self, ui: &mut egui::Ui, busy: bool) {
        use update::State::*;
        let state = self.updater.state();
        if matches!(state, Idle) { return; }
        egui::Frame::new().fill(CARD).stroke(egui::Stroke::new(1.0, HONEY)).corner_radius(10.0).inner_margin(16.0).show(ui, |ui| {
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
                Downloading(f) => { ui.add(egui::ProgressBar::new(f).fill(JAM).text(format!("Updating the dashboard {:.0}%", f * 100.0))); }
                Ready(i) => if busy { ui.label("The update is ready. The dashboard restarts when the installs are done."); } else { self.updater.install_and_restart(i) },
            }
        });
    }

    fn card(&mut self, ui: &mut egui::Ui, s: &State, r: &Repo) -> Option<Do> {
        let mut todo = None;
        let (plan, have, latest) = (r.plan(), s.installed.get(&r.name), r.latest());
        let update = have.is_some_and(|i| i.version != latest);
        egui::Frame::new().fill(CARD).corner_radius(10.0).inner_margin(16.0).show(ui, |ui| {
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
                                Some(i) if i.source => (if update { "Source code, newer version available".into() } else { "Source code, up to date".to_string() }, if update { HONEY } else { GOOD }),
                                Some(i) if update => (format!("{} installed, {latest} available", i.version), HONEY),
                                Some(i) => (format!("{} installed, up to date", i.version), GOOD),
                                None => (about(r, &plan), SOFT),
                            };
                            ui.label(RichText::new(line).color(color));
                        });
                    });
                });
                match s.jobs.get(&r.name) {
                    Some(Job::Waiting) => { ui.label(RichText::new("Waiting its turn").color(SOFT)); }
                    Some(Job::Working(what, Some(f))) => { ui.add(egui::ProgressBar::new(*f).fill(JAM).text(format!("{what} {:.0}%", f * 100.0))); }
                    Some(Job::Working(what, None)) => { ui.horizontal(|ui| { ui.spinner(); ui.label(what); }); }
                    Some(Job::Failed(e)) => { ui.label(RichText::new(e).color(BAD)); }
                    None => {}
                }
                ui.horizontal(|ui| {
                    ui.hyperlink_to("GitHub", &r.html_url);
                    if have.is_some() && !s.busy(&r.name) {
                        ui.add_space(8.0);
                        if self.confirm.as_ref() == Some(&r.name) {
                            ui.label(RichText::new("Move its folder to the Recycle Bin?").color(SOFT));
                            if ui.link(RichText::new("Yes, remove").color(BAD)).clicked() { todo = Some(Do::Remove(r.name.clone())); }
                            if ui.link("Keep").clicked() { self.confirm = None; }
                        } else if ui.link("Remove").clicked() { self.confirm = Some(r.name.clone()); }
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

fn title(t: &str, size: f32) -> RichText { RichText::new(t).size(size) }
fn main_button(t: &str) -> egui::Button<'_> { egui::Button::new(title(t, 17.0).color(Color32::WHITE)).fill(JAM).min_size(egui::vec2(96.0, 34.0)) }
fn quiet_button(t: &str) -> egui::Button<'_> { egui::Button::new(RichText::new(t).color(TEXT)).min_size(egui::vec2(0.0, 34.0)) }

/// Next to the exe, then where Windows keeps fonts installed for everyone and for this user.
fn font_folders() -> Vec<PathBuf> {
    let beside = std::env::current_exe().ok().and_then(|e| e.parent().map(PathBuf::from));
    let user = std::env::var_os("LOCALAPPDATA").map(|d| PathBuf::from(d).join("Microsoft\\Windows\\Fonts"));
    beside.into_iter().chain([PathBuf::from("C:\\Windows\\Fonts")]).chain(user).collect()
}

/// The first readable font file named Papyrus-something. A damaged one is skipped: egui would crash on it.
fn papyrus(folders: &[PathBuf]) -> Option<Vec<u8>> {
    folders.iter().flat_map(|d| std::fs::read_dir(d).into_iter().flatten().flatten())
        .filter(|e| { let n = e.file_name().to_string_lossy().to_lowercase(); n.starts_with("papyrus") && (n.ends_with(".ttf") || n.ends_with(".otf")) })
        .filter_map(|e| std::fs::read(e.path()).ok())
        .find(|b| skrifa::FontRef::new(b).is_ok_and(|f| { use skrifa::MetadataProvider; f.charmap().map('a').is_some() }))
}

fn style(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    let mut family: Vec<String> = Vec::new();
    // Papyrus comes with Microsoft Office and may not be passed on, so it is used only
    // where the user has it. Macondo is the free stand-in, Segoe has the letters it lacks.
    if let Some(b) = papyrus(&font_folders()) {
        fonts.font_data.insert("papyrus".into(), Arc::new(egui::FontData::from_owned(b)));
        family.push("papyrus".into());
    }
    fonts.font_data.insert("macondo".into(), Arc::new(egui::FontData::from_static(include_bytes!("../assets/macondo/Macondo-Regular.ttf"))));
    family.push("macondo".into());
    if let Ok(b) = std::fs::read("C:\\Windows\\Fonts\\segoeui.ttf") {
        fonts.font_data.insert("segoe".into(), Arc::new(egui::FontData::from_owned(b)));
        family.push("segoe".into());
    }
    fonts.families.get_mut(&egui::FontFamily::Proportional).unwrap().splice(0..0, family);
    ctx.set_fonts(fonts);
    ctx.set_theme(egui::Theme::Dark);
    ctx.style_mut_of(egui::Theme::Dark, |s| {
        for f in s.text_styles.values_mut() { f.size = 16.0; }
        s.spacing.button_padding = egui::vec2(14.0, 6.0);
        let v = &mut s.visuals;
        v.panel_fill = BG;
        v.window_fill = CARD;
        v.extreme_bg_color = Color32::from_rgb(0x12, 0x0c, 0x10);
        v.override_text_color = None;
        v.widgets.noninteractive.fg_stroke.color = TEXT;
        v.hyperlink_color = HONEY;
        for (w, c) in [(&mut v.widgets.inactive, 0x3a2b36), (&mut v.widgets.hovered, 0x4b3846), (&mut v.widgets.active, 0x5c4556)] {
            let c = Color32::from_rgb((c >> 16) as u8, (c >> 8) as u8, c as u8);
            w.weak_bg_fill = c; w.bg_fill = c; w.corner_radius = 8.0.into(); w.fg_stroke.color = TEXT;
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn papyrus_is_found_by_name_and_damaged_files_are_skipped() {
        let d = std::env::temp_dir().join(format!("sj-font-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let font = include_bytes!("../assets/macondo/Macondo-Regular.ttf"); // stands in for the real one
        std::fs::write(d.join("other.ttf"), font).unwrap();
        std::fs::write(d.join("papyrus-a.ttf"), "not a font").unwrap();
        assert!(papyrus(&[d.join("missing"), d.clone()]).is_none());
        std::fs::write(d.join("Papyrus-Font.TTF"), font).unwrap();
        assert_eq!(papyrus(&[d.clone()]).unwrap(), font);
        std::fs::remove_dir_all(d).unwrap();
    }
}
