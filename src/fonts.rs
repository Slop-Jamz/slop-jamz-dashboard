//! The settings: which font is in use, out of which, how large everything is, the window size, and whether the startup screen, animations and which mouse pointer show.
use crate::install;
use crate::pointer::Cursor;
use crate::window;
use eframe::egui::{self, FontData, FontFamily, FontTweak};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::Arc;

const STINGALING3: &[u8] = include_bytes!("../assets/stingaling/Stingaling-3.0.ttf");
const STINGALING2: &[u8] = include_bytes!("../assets/stingaling/Stingaling-2.0.ttf");
const STINGALING1: &[u8] = include_bytes!("../assets/stingaling/Stingaling-1.0.ttf");

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Font {
    Papyrus,
    /// 2.0 with a clearer capital H.
    #[serde(rename = "Stingaling 3.0")]
    Stingaling3,
    /// Wider than 1.0.
    #[serde(rename = "Stingaling 2.0")]
    Stingaling2,
    #[serde(rename = "Stingaling 1.0")]
    Stingaling1,
    Plain,
}

impl Font {
    pub const ALL: [Font; 5] = [Font::Papyrus, Font::Stingaling3, Font::Stingaling2, Font::Stingaling1, Font::Plain];
    pub fn name(self) -> &'static str {
        match self {
            Font::Papyrus => "Papyrus",
            Font::Stingaling3 => "Stingaling 3.0",
            Font::Stingaling2 => "Stingaling 2.0",
            Font::Stingaling1 => "Stingaling 1.0",
            Font::Plain => "Plain",
        }
    }
    /// The family that always shows this font, for the list in the settings.
    pub fn family(self) -> FontFamily { FontFamily::Name(self.name().into()) }
}

/// Kept next to the installed apps. An unreadable file means the defaults.
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Settings { font: Option<Font>, scale: Option<f32>, skip_intro: bool, animations: Option<bool>, cursor: Option<Cursor>, window: Option<window::Place>, /* 0.5.0 */ #[serde(skip_serializing)] stinger: Option<bool> }

/// The sizes to choose from. Ctrl with + or - also sets others in between.
pub const SCALES: [f32; 8] = [0.8, 0.9, 1.0, 1.1, 1.25, 1.5, 1.75, 2.0];

fn settings_file() -> PathBuf { install::root().join(".settings.json") }

fn saved() -> Settings { std::fs::read(settings_file()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default() }
fn within(scale: f32) -> f32 { scale.clamp(SCALES[0], SCALES[SCALES.len() - 1]) }
/// 0.5.0 only had the stinger on or off.
fn cursor(s: &Settings) -> Cursor { s.cursor.unwrap_or(if s.stinger == Some(false) { Cursor::Normal } else { Cursor::Stingaling2 }) }
fn saved_scale() -> f32 { within(saved().scale.unwrap_or(1.0)) }

pub struct Fonts { chosen: Option<Font>, pub scale: f32, pub skip_intro: bool, pub animations: bool, pub cursor: Cursor, /** As the user left it. */ pub window: Option<window::Place>, papyrus: Option<Arc<FontData>>, plain: Option<Arc<FontData>> }

impl Fonts {
    pub fn load() -> Fonts {
        Fonts {
            chosen: saved().font,
            scale: saved_scale(),
            skip_intro: saved().skip_intro,
            animations: saved().animations.unwrap_or(true),
            cursor: cursor(&saved()),
            window: saved().window,
            papyrus: papyrus(&folders()).map(|b| Arc::new(FontData::from_owned(b))),
            plain: std::fs::read("C:\\Windows\\Fonts\\segoeui.ttf").ok().map(|b| Arc::new(FontData::from_owned(b))),
        }
    }

    /// Papyrus is a paid font that may not be passed on, so it is only there if the user has it.
    pub fn available(&self, f: Font) -> bool { f != Font::Papyrus || self.papyrus.is_some() }

    /// The user's choice; without one, Papyrus for those who have it and else our own.
    pub fn current(&self) -> Font {
        let default = if self.papyrus.is_some() { Font::Papyrus } else { Font::Stingaling3 };
        self.chosen.filter(|f| self.available(*f)).unwrap_or(default)
    }

    pub fn choose(&mut self, f: Font, ctx: &egui::Context) {
        self.chosen = Some(f);
        self.save();
        self.apply(ctx);
    }

    /// Remembers a new size, whether from the settings or the keyboard.
    pub fn keep_scale(&mut self, ctx: &egui::Context) {
        let now = within(ctx.zoom_factor());
        ctx.set_zoom_factor(now);
        if now != self.scale { self.scale = now; self.save(); }
    }

    pub fn save(&self) {
        let _ = std::fs::create_dir_all(install::root());
        let _ = std::fs::write(settings_file(), serde_json::to_vec(&Settings { font: self.chosen, scale: Some(self.scale), skip_intro: self.skip_intro, animations: Some(self.animations), cursor: Some(self.cursor), window: self.window, stinger: None }).unwrap());
    }

    pub fn apply(&self, ctx: &egui::Context) { ctx.set_fonts(self.definitions()); }

    fn definitions(&self) -> egui::FontDefinitions {
        let mut d = egui::FontDefinitions::default();
        let scaled = |b: &'static [u8], scale| Arc::new(FontData::from_static(b).tweak(FontTweak { scale, ..Default::default() }));
        d.font_data.insert(Font::Stingaling3.name().into(), scaled(STINGALING3, 1.08));
        d.font_data.insert(Font::Stingaling2.name().into(), scaled(STINGALING2, 1.08));
        d.font_data.insert(Font::Stingaling1.name().into(), scaled(STINGALING1, 1.08));
        if let Some(p) = &self.papyrus { d.font_data.insert("Papyrus".into(), p.clone()); }
        // Also has the letters the others lack; egui's own fonts come last, for symbols.
        let mut rest = d.families[&FontFamily::Proportional].clone();
        if let Some(p) = &self.plain { d.font_data.insert("Plain".into(), p.clone()); rest.insert(0, "Plain".into()); }
        let list = |f: Font| {
            let mut l = rest.clone();
            if f != Font::Plain && self.available(f) { l.insert(0, f.name().into()); }
            l
        };
        for f in Font::ALL { d.families.insert(f.family(), list(f)); }
        d.families.insert(FontFamily::Proportional, list(self.current()));
        d
    }
}

/// Next to the exe, then where Windows keeps fonts installed for everyone and for this user.
fn folders() -> Vec<PathBuf> {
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

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn papyrus_is_found_by_name_and_damaged_files_are_skipped() {
        let d = std::env::temp_dir().join(format!("sj-font-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let font = STINGALING1; // stands in for the real one
        std::fs::write(d.join("other.ttf"), font).unwrap();
        std::fs::write(d.join("papyrus-a.ttf"), "not a font").unwrap();
        assert!(papyrus(&[d.join("missing"), d.clone()]).is_none());
        std::fs::write(d.join("Papyrus-Font.TTF"), font).unwrap();
        assert_eq!(papyrus(&[d.clone()]).unwrap(), font);
        std::fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn default_and_choice() {
        let some = || Some(Arc::new(FontData::from_static(&[])));
        let f = |chosen, has: bool| Fonts { chosen, scale: 1.0, skip_intro: false, animations: true, cursor: Cursor::Normal, window: None, papyrus: if has { some() } else { None }, plain: None }.current();
        assert_eq!(f(None, true), Font::Papyrus);
        assert_eq!(f(None, false), Font::Stingaling3);
        assert_eq!(f(Some(Font::Stingaling1), true), Font::Stingaling1);
        assert_eq!(f(Some(Font::Papyrus), false), Font::Stingaling3); // its file was taken away
        assert!(serde_json::from_str::<Settings>("{}").unwrap().font.is_none());
    }
    #[test]
    fn settings_from_before_sizes_still_load() {
        let s: Settings = serde_json::from_str(r#"{"font":"Stingaling 1.0"}"#).unwrap();
        assert_eq!((s.font, s.scale), (Some(Font::Stingaling1), None));
        let s: Settings = serde_json::from_str(r#"{"font":null,"scale":1.5}"#).unwrap();
        assert_eq!((s.font, s.scale), (None, Some(1.5)));
        assert!(!s.skip_intro);
        let read = |t: &str| cursor(&serde_json::from_str(t).unwrap());
        assert_eq!(read("{}"), Cursor::Stingaling2);
        assert_eq!(read(r#"{"stinger":false}"#), Cursor::Normal);
        assert_eq!(read(r#"{"stinger":false,"cursor":"Stingaling"}"#), Cursor::Stingaling);
        assert_eq!((within(0.01), within(1.3), within(99.0)), (0.8, 1.3, 2.0));
    }
    #[test]
    fn our_fonts_cover_every_plain_character() {
        use skrifa::MetadataProvider;
        for font in [STINGALING1, STINGALING2, STINGALING3] {
            let f = skrifa::FontRef::new(font).unwrap();
            for c in (' '..='~').chain("…–—•‘’“”éüñç".chars()) { assert!(f.charmap().map(c).is_some(), "{c}"); }
        }
    }
}
