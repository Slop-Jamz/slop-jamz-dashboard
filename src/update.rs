//! Updates the dashboard itself from the releases of its own repo. A release holds
//! the exe and `update.json`, which names the version, size and hash (see release.ps1).
//! It is read from github.com rather than the API, so it works when the hourly limit is used up.
use crate::catalog::{self, Asset};
use crate::install;
use serde::Deserialize;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

const RELEASES: &str = "https://github.com/Slop-Jamz/slop-jamz-dashboard/releases";
const EXE: &str = "Slop-Jamz.exe";
const MAX_SIZE: u64 = 300 << 20;
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Info { pub version: String, pub sha256: String, pub size: u64, pub notes: String }

#[derive(Clone)]
pub enum State { Idle, Available(Info), Downloading(f32), Ready(Info), Failed(Info, String) }

#[derive(Clone)]
pub struct Updater { state: Arc<Mutex<State>>, repaint: Arc<dyn Fn() + Send + Sync> }

impl Updater {
    pub fn new(repaint: impl Fn() + Send + Sync + 'static) -> Updater { Updater { state: Arc::new(Mutex::new(State::Idle)), repaint: Arc::new(repaint) } }
    pub fn state(&self) -> State { self.state.lock().unwrap().clone() }
    fn set(&self, s: State) { *self.state.lock().unwrap() = s; (self.repaint)(); }

    /// Looks for a newer version. Failing is not worth a message: the repo list reports it.
    pub fn check(&self) {
        if matches!(self.state(), State::Downloading(..) | State::Ready(_)) { return; }
        let me = self.clone();
        std::thread::spawn(move || if let Ok(found) = check() {
            // the user may have started the download meanwhile
            if !matches!(me.state(), State::Downloading(..) | State::Ready(_)) { me.set(found.map_or(State::Idle, State::Available)); }
        });
    }

    pub fn download(&self, info: Info) {
        self.set(State::Downloading(0.0));
        let me = self.clone();
        std::thread::spawn(move || {
            let r = download(&info, &|_, f| me.set(State::Downloading(f.unwrap_or(0.0))));
            me.set(match r { Ok(()) => State::Ready(info), Err(e) => State::Failed(info, e) });
        });
    }

    /// Swaps the new exe in and starts it. Only returns if that didn't work.
    pub fn install_and_restart(&self, info: Info) {
        let r = exe_path().and_then(|exe| {
            swap(&exe)?;
            std::process::Command::new(&exe).spawn().map(|_| ()).map_err(|e| {
                // put the working version back
                let _ = std::fs::rename(&exe, beside(&exe, "new"));
                let _ = std::fs::rename(beside(&exe, "old"), &exe);
                format!("the new version didn't start: {e}")
            })
        });
        match r { Ok(()) => std::process::exit(0), Err(e) => self.set(State::Failed(info, e)) }
    }
}

/// SLOPJAMZ_UPDATE_URL points a test at another server.
fn base() -> String { std::env::var("SLOPJAMZ_UPDATE_URL").unwrap_or_else(|_| RELEASES.into()) }

fn check() -> Result<Option<Info>, String> {
    let mut r = catalog::agent(30).get(format!("{}/latest/download/update.json", base())).call().map_err(catalog::explain)?;
    let text = r.body_mut().with_config().limit(256 * 1024).read_to_string().map_err(catalog::explain)?;
    newer(&text, VERSION)
}

/// The version `text` describes, if it is newer than `mine`.
fn newer(text: &str, mine: &str) -> Result<Option<Info>, String> {
    let i: Info = serde_json::from_str(text).map_err(|e| e.to_string())?;
    if i.size > MAX_SIZE || i.sha256.len() != 64 { return Err("odd update information".into()); }
    Ok((number(&i.version)? > number(mine)?).then_some(i))
}

fn download(i: &Info, progress: &dyn Fn(&str, Option<f32>)) -> Result<(), String> {
    let url = format!("{}/download/v{}/{EXE}", base(), i.version);
    let a = Asset { name: EXE.into(), size: i.size, digest: Some(format!("sha256:{}", i.sha256.to_lowercase())), browser_download_url: url.clone() };
    let new = beside(&exe_path()?, "new");
    install::download(&url, &new, Some(&a), progress).map_err(|e| { let _ = std::fs::remove_file(&new); e })
}

fn number(v: &str) -> Result<[u32; 3], String> {
    let p: Option<Vec<u32>> = v.split('.').map(|x| x.parse().ok()).collect();
    p.and_then(|p| p.try_into().ok()).ok_or_else(|| format!("bad version number {v:?}"))
}

fn exe_path() -> Result<PathBuf, String> { std::env::current_exe().map_err(|e| e.to_string()) }

/// `App.exe` -> `App.exe.new`
fn beside(exe: &Path, ext: &str) -> PathBuf {
    let mut n = exe.file_name().unwrap_or_default().to_os_string();
    n.push(format!(".{ext}"));
    exe.with_file_name(n)
}

/// Windows lets a running exe be renamed, but not overwritten.
fn swap(exe: &Path) -> Result<(), String> {
    let (new, old) = (beside(exe, "new"), beside(exe, "old"));
    let _ = std::fs::remove_file(&old);
    std::fs::rename(exe, &old).map_err(|e| format!("can't replace the dashboard: {e}"))?;
    std::fs::rename(&new, exe).map_err(|e| {
        let _ = std::fs::rename(&old, exe);
        format!("can't replace the dashboard: {e}")
    })
}

/// Removes what an update left behind. The previous version may still be closing.
pub fn clean_up() {
    let Ok(exe) = exe_path() else { return };
    let old = beside(&exe, "old");
    if !old.exists() { return; }
    std::thread::spawn(move || for _ in 0..20 {
        if std::fs::remove_file(&old).is_ok() { return; }
        std::thread::sleep(Duration::from_millis(500));
    });
}

/// The installer opens the dashboard with `--remove-installer <its own path>`, because a
/// running exe can't delete itself. It may still be closing, so this keeps trying for a while.
pub fn remove_installer() {
    let mut args = std::env::args_os().skip(1);
    if args.next().is_none_or(|a| a != "--remove-installer") { return; }
    let Some(setup) = args.next().map(PathBuf::from) else { return };
    std::thread::spawn(move || {
        if !is_our_installer(&setup) { return; }
        for _ in 0..60 {
            if std::fs::remove_file(&setup).is_ok() || !setup.exists() { return; }
            std::thread::sleep(Duration::from_millis(500));
        }
    });
}

/// So nothing else can be deleted this way: the title in the exe's version information has to
/// match (AssemblyTitle in installer/Installer.cs). The file's name may be anything, as in "Setup (1).exe".
fn is_our_installer(p: &Path) -> bool {
    let title: Vec<u8> = "Slop Jamz Dashboard Setup".encode_utf16().flat_map(u16::to_le_bytes).collect();
    p.is_absolute() && p.extension().is_some_and(|e| e.eq_ignore_ascii_case("exe"))
        && std::fs::metadata(p).is_ok_and(|m| m.is_file() && m.len() < 5 << 20)
        && std::fs::read(p).is_ok_and(|b| b.starts_with(b"MZ") && b.windows(title.len()).any(|w| w == title))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_the_installer_can_be_removed() {
        let d = std::env::temp_dir().join(format!("sj-setup-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let title: Vec<u8> = "Slop Jamz Dashboard Setup".encode_utf16().flat_map(u16::to_le_bytes).collect();
        let ours = [b"MZ..".as_slice(), &title].concat();
        for (name, data, want) in [("Setup (1).exe", &ours[..], true), ("other.exe", b"MZ something else", false), ("notes.txt", &ours, false), ("text.exe", &title, false)] {
            std::fs::write(d.join(name), data).unwrap();
            assert_eq!(is_our_installer(&d.join(name)), want, "{name}");
        }
        assert!(!is_our_installer(&d) && !is_our_installer(Path::new("Setup (1).exe")) && !is_our_installer(&d.join("gone.exe")));
        std::fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn only_newer_versions_are_offered() {
        let j = |v: &str| format!(r#"{{"version":"{v}","sha256":"{}","size":5,"notes":"n"}}"#, "a".repeat(64));
        assert!(newer(&j("0.10.0"), "0.9.9").unwrap().is_some());
        assert!(newer(&j("0.2.0"), "0.2.0").unwrap().is_none());
        assert!(newer(&j("0.1.9"), "0.2.0").unwrap().is_none());
        assert!(newer(&j("1.0"), "0.2.0").is_err());
        assert!(newer("{}", "0.2.0").is_err());
    }
    #[test]
    fn swap_keeps_the_app_when_there_is_no_new_file() {
        let d = std::env::temp_dir().join(format!("sj-swap-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let exe = d.join("a.exe");
        std::fs::write(&exe, "1").unwrap();
        assert!(swap(&exe).is_err());
        assert_eq!(std::fs::read_to_string(&exe).unwrap(), "1");
        std::fs::write(beside(&exe, "new"), "2").unwrap();
        swap(&exe).unwrap();
        assert_eq!(std::fs::read_to_string(&exe).unwrap(), "2");
        std::fs::remove_dir_all(d).unwrap();
    }
}
