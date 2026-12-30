//! Puts repos into `Slop Jamz\<repo>` next to the dashboard's exe, updates and removes them.
use crate::catalog::{self, Asset, Plan, Repo};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::time::{Duration, SystemTime};
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

const FOLDER: &str = "Slop Jamz";
const LIST: &str = ".catalog.json";
const RECORD: &str = ".slopjamz.json";
/// A replaced file that was still in use; deleted at the next start.
const OLD: &str = "sjold";
const MAX_SIZE: u64 = 4 << 30;

/// Kept in the installed folder.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Installed {
    pub version: String,
    /// What "Open" starts, relative to the folder. None: only the folder can be opened.
    pub launch: Option<String>,
    pub source: bool,
}

/// SLOPJAMZ_DIR points a test at another folder.
pub fn root() -> PathBuf {
    if let Some(d) = std::env::var_os("SLOPJAMZ_DIR") { return d.into(); }
    let exe = std::env::current_exe().unwrap_or_default();
    exe.parent().unwrap_or(Path::new("")).join(FOLDER)
}

/// Version 0.2.0 installed into the user's folder: brings those apps here. One that
/// is running, or on another drive, can't be moved and stays; the next start tries again.
pub fn move_old_installs() {
    if let Some(home) = std::env::var_os("USERPROFILE") { move_installs(&Path::new(&home).join(FOLDER), &root()); }
}

fn move_installs(old: &Path, new: &Path) {
    if !old.is_dir() || fs::canonicalize(old).ok() == fs::canonicalize(new).ok() { return; }
    for d in fs::read_dir(old).into_iter().flatten().flatten() {
        let to = new.join(d.file_name());
        if d.path().join(RECORD).is_file() && !to.exists() && fs::create_dir_all(new).is_ok() { let _ = fs::rename(d.path(), to); }
    }
    // Tidy up only if nothing but the saved list is left.
    let left: Vec<_> = fs::read_dir(old).into_iter().flatten().flatten().map(|e| e.file_name()).collect();
    if left.iter().all(|n| n == LIST) { let _ = fs::remove_file(old.join(LIST)); let _ = fs::remove_dir(old); }
}
pub fn folder(repo: &str) -> PathBuf { root().join(repo) }

pub fn installed(repo: &Repo) -> Option<Installed> {
    let dir = folder(&repo.name);
    let mut i: Installed = serde_json::from_slice(&fs::read(dir.join(RECORD)).ok()?).ok()?;
    // Installed by a dashboard that couldn't open pages yet (before 0.4.0).
    if i.launch.is_none() && !i.source { i.launch = find_page(&dir, &repo.name); }
    if let Some(l) = &i.launch {
        let exe = dir.join(l);
        if !exe.is_file() { return None; }
        // Apps can update themselves, so go by the file, not by what was installed.
        if let Some(h) = hash(&exe) {
            let is = |a: &Asset| a.digest.as_deref() == Some(h.as_str());
            if let Some(r) = repo.releases.iter().find(|r| r.assets.iter().any(is)) { i.version = r.tag_name.clone(); }
        }
    }
    Some(i)
}

fn hash(p: &Path) -> Option<String> {
    let (mut f, mut h, mut buf) = (fs::File::open(p).ok()?, Sha256::new(), vec![0u8; 1 << 16]);
    loop { match f.read(&mut buf).ok()? { 0 => break, n => h.update(&buf[..n]) } }
    Some(digest(h))
}
fn digest(h: Sha256) -> String { "sha256:".to_string() + &h.finalize().iter().map(|b| format!("{b:02x}")).collect::<String>() }

/// Downloads, checks and puts in place. `progress` gets what is happening and how far it is.
pub fn install(repo: &Repo, progress: &dyn Fn(&str, Option<f32>)) -> Result<Installed, String> {
    let stage = root().join(".staging").join(&repo.name);
    let _ = fs::remove_dir_all(&stage);
    fs::create_dir_all(&stage).map_err(|e| format!("can't write to the dashboard's folder ({e}). Move the dashboard somewhere like Documents and try again"))?;
    let r = install_in(repo, &stage, progress);
    let _ = fs::remove_dir_all(&stage);
    let _ = fs::remove_dir(root().join(".staging")); // only goes when empty
    r
}

fn install_in(repo: &Repo, stage: &Path, progress: &dyn Fn(&str, Option<f32>)) -> Result<Installed, String> {
    let (files, dir) = (stage.join("files"), folder(&repo.name));
    fs::create_dir_all(&files).map_err(text)?;
    let version = repo.latest();
    let done = match repo.plan() {
        Plan::App(_, a) => {
            let launch = if a.name.to_lowercase().ends_with(".zip") {
                let zip = stage.join("download.zip");
                fetch_asset(&a, &zip, progress)?;
                progress("Unpacking", None);
                let top = unzip(&zip, &files)?;
                let launch = find_program(&top, &repo.name).or_else(|| find_page(&top, &repo.name));
                merge(&top, &dir)?;
                launch
            } else {
                if !catalog::safe_name(&a.name) { return Err(format!("odd file name {:?}", a.name)); }
                fetch_asset(&a, &files.join(&a.name), progress)?;
                merge(&files, &dir)?;
                Some(a.name.clone())
            };
            Installed { version, launch, source: false }
        }
        Plan::Files(r) => {
            for a in r.assets.iter().filter(|a| !catalog::is_metadata(&a.name)) {
                if !catalog::safe_name(&a.name) { return Err(format!("odd file name {:?}", a.name)); }
                fetch_asset(a, &files.join(&a.name), progress)?;
            }
            let launch = find_page(&files, &repo.name);
            merge(&files, &dir)?;
            Installed { version, launch, source: false }
        }
        Plan::Source => {
            let zip = stage.join("download.zip");
            let url = format!("{}/repos/{}/{}/zipball/{}", catalog::api(), catalog::ORG, repo.name, repo.default_branch);
            download(&url, &zip, None, progress).map_err(|e| if e.starts_with("not found") { "this repo is still empty".into() } else { e })?;
            progress("Unpacking", None);
            let top = unzip(&zip, &files)?;
            // The old copy may hold the user's own edits: it goes to the Recycle Bin.
            if dir.exists() { recycle(&dir)?; }
            merge(&top, &dir)?;
            Installed { version, launch: None, source: true }
        }
    };
    fs::write(dir.join(RECORD), serde_json::to_vec_pretty(&done).unwrap()).map_err(text)?;
    Ok(done)
}

fn text(e: std::io::Error) -> String { e.to_string() }

fn fetch_asset(a: &Asset, to: &Path, progress: &dyn Fn(&str, Option<f32>)) -> Result<(), String> {
    download(&a.browser_download_url, to, Some(a), progress)
}

pub fn download(url: &str, to: &Path, expect: Option<&Asset>, progress: &dyn Fn(&str, Option<f32>)) -> Result<(), String> {
    progress("Downloading", expect.map(|_| 0.0));
    let mut r = catalog::agent(3600).get(url).call().map_err(catalog::explain)?;
    let mut body = r.body_mut().with_config().limit(expect.map_or(MAX_SIZE, |a| a.size + 1)).reader();
    let mut out = fs::File::create(to).map_err(text)?;
    let (mut h, mut buf, mut n, mut told) = (Sha256::new(), vec![0u8; 1 << 16], 0u64, 0u64);
    loop {
        let k = body.read(&mut buf).map_err(|e| format!("download interrupted: {e}"))?;
        if k == 0 { break; }
        out.write_all(&buf[..k]).map_err(|e| format!("can't save the download: {e}"))?;
        h.update(&buf[..k]);
        n += k as u64;
        if n - told > 256 * 1024 { told = n; progress("Downloading", expect.map(|a| n as f32 / a.size.max(1) as f32)); }
    }
    if let Some(a) = expect {
        if n != a.size || a.digest.as_ref().is_some_and(|d| d.starts_with("sha256:") && *d != digest(h)) {
            return Err("the download doesn't match what was published. Try again".into());
        }
    }
    Ok(())
}

/// Returns the folder with the contents: a zip's single top folder is skipped.
fn unzip(zip: &Path, to: &Path) -> Result<PathBuf, String> {
    let mut z = zip::ZipArchive::new(fs::File::open(zip).map_err(text)?).map_err(|e| format!("damaged zip: {e}"))?;
    z.extract(to).map_err(|e| format!("can't unpack: {e}"))?;
    let all: Vec<_> = fs::read_dir(to).map_err(text)?.flatten().collect();
    Ok(match &all[..] { [one] if one.path().is_dir() => one.path(), _ => to.to_path_buf() })
}

/// All files below `dir`, relative to it.
fn walk(dir: &Path) -> Vec<PathBuf> {
    let (mut out, mut todo) = (Vec::new(), vec![dir.to_path_buf()]);
    while let Some(d) = todo.pop() {
        for e in fs::read_dir(d).into_iter().flatten().flatten() {
            match e.file_type() {
                Ok(t) if t.is_dir() => todo.push(e.path()),
                Ok(t) if t.is_file() => out.push(e.path().strip_prefix(dir).unwrap().to_path_buf()),
                _ => {}
            }
        }
    }
    out
}

/// The program in an unpacked zip: named like the repo if possible, else nearest the top.
fn find_program(dir: &Path, repo: &str) -> Option<String> {
    walk(dir).into_iter().filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("exe")) && p.components().count() <= 3)
        .filter(|p| { let n = plain(&p.file_stem().unwrap().to_string_lossy()); !["unins", "crash", "helper", "redist"].iter().any(|w| n.contains(w)) })
        .min_by_key(|p| (plain(&p.file_stem().unwrap().to_string_lossy()) != plain(repo), p.components().count(), p.clone()))
        .map(|p| p.to_string_lossy().into_owned())
}

/// For projects that are a web page: one at the top named like the repo, else index.html.
/// Any other page (a manual, say) is not the project itself.
fn find_page(dir: &Path, repo: &str) -> Option<String> {
    let pages: Vec<_> = walk(dir).into_iter().filter(|p| p.components().count() == 1 && p.extension().is_some_and(|e| e.eq_ignore_ascii_case("html") || e.eq_ignore_ascii_case("htm"))).collect();
    [plain(repo), "index".into()].iter().find_map(|n| pages.iter().find(|p| plain(&p.file_stem().unwrap().to_string_lossy()) == *n))
        .map(|p| p.to_string_lossy().into_owned())
}

/// For comparing names: "Key Finder" and "key-finder" are the same.
fn plain(s: &str) -> String { s.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect() }

fn old_name(p: &Path) -> PathBuf {
    let mut n = p.file_name().unwrap_or_default().to_os_string();
    n.push(format!(".{OLD}"));
    p.with_file_name(n)
}

/// Moves new files over the installed ones and keeps everything else there (settings,
/// saves). Windows lets a running program be renamed but not overwritten, hence the
/// detour. If one file fails, all are put back.
fn merge(from: &Path, to: &Path) -> Result<(), String> {
    let mut done: Vec<(PathBuf, bool)> = Vec::new();
    let mut put = |rel: &Path| -> std::io::Result<()> {
        let (src, dst) = (from.join(rel), to.join(rel));
        fs::create_dir_all(dst.parent().unwrap())?;
        let had = dst.exists();
        if had { let _ = fs::remove_file(old_name(&dst)); fs::rename(&dst, old_name(&dst))?; }
        if let Err(e) = fs::rename(&src, &dst) {
            if had { let _ = fs::rename(old_name(&dst), &dst); }
            return Err(e);
        }
        done.push((dst, had));
        Ok(())
    };
    let r = walk(from).iter().try_for_each(|p| put(p).map_err(|e| format!("can't replace {}. Close the app and try again ({e})", p.display())));
    for (dst, had) in done.iter().rev() {
        if r.is_ok() { if *had { let _ = fs::remove_file(old_name(dst)); } }
        else { let _ = fs::remove_file(dst); if *had { let _ = fs::rename(old_name(dst), dst); } }
    }
    r
}

/// Deletes replaced files that were in use when they were replaced.
pub fn clean_up() {
    std::thread::spawn(|| for d in fs::read_dir(root()).into_iter().flatten().flatten() {
        if !d.path().join(RECORD).is_file() { continue; }
        for p in walk(&d.path()) { if p.extension().is_some_and(|e| e == OLD) { let _ = fs::remove_file(d.path().join(p)); } }
    });
}

pub fn remove(repo: &str) -> Result<(), String> { recycle(&folder(repo)) }

fn recycle(dir: &Path) -> Result<(), String> {
    use std::os::windows::ffi::OsStrExt;
    use windows::Win32::UI::Shell::*;
    let from: Vec<u16> = dir.as_os_str().encode_wide().chain([0, 0]).collect(); // a list, so two zeros
    let mut op = SHFILEOPSTRUCTW {
        wFunc: FO_DELETE,
        pFrom: windows::core::PCWSTR(from.as_ptr()),
        fFlags: (FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_SILENT | FOF_NOERRORUI).0 as u16,
        ..Default::default()
    };
    let code = unsafe { SHFileOperationW(&mut op) };
    if code != 0 || op.fAnyOperationsAborted.as_bool() || dir.exists() { return Err("some files are in use. Close the app and try again".into()); }
    Ok(())
}

pub fn open(repo: &str, i: &Installed) -> Result<(), String> {
    let dir = folder(repo);
    let Some(l) = &i.launch else { open_folder(&dir); return Ok(()) };
    let exe = dir.join(l);
    let mut c = if l.to_lowercase().ends_with(".msi") {
        let mut c = std::process::Command::new("msiexec"); c.arg("/i").arg(&exe); c
    } else {
        // through the shell, so programs that need administrator rights can ask for them
        let mut c = std::process::Command::new("explorer"); c.arg(&exe); c
    };
    c.current_dir(exe.parent().unwrap_or(&dir)).spawn().map(|_| ()).map_err(|e| format!("didn't start: {e}"))
}

pub fn open_folder(dir: &Path) {
    let _ = fs::create_dir_all(dir);
    let _ = std::process::Command::new("explorer").arg(dir).spawn();
}

/// The last list from GitHub, for when it can't be reached.
/// How long a saved list is good enough at a start. GitHub allows 60 lookups an hour, and a new list takes one for every repo.
pub const FRESH: Duration = Duration::from_secs(60 * 60);
/// When the saved list came from GitHub.
pub fn list_time() -> Option<SystemTime> { fs::metadata(root().join(LIST)).and_then(|m| m.modified()).ok() }
/// A time in the future, as after correcting the clock, says nothing.
pub fn is_fresh(at: Option<SystemTime>) -> bool { at.and_then(|t| t.elapsed().ok()).is_some_and(|age| age < FRESH) }

pub fn saved_list() -> Vec<Repo> { fs::read(root().join(LIST)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default() }
pub fn save_list(r: &[Repo]) {
    let _ = fs::create_dir_all(root());
    let _ = fs::write(root().join(LIST), serde_json::to_vec(r).unwrap());
}

#[cfg(test)]
mod tests {
    use super::*;
    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("sj-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }
    #[test]
    fn lists_are_fresh_for_an_hour() {
        let ago = |minutes: u64| Some(SystemTime::now() - Duration::from_secs(minutes * 60));
        assert!(is_fresh(ago(0)) && is_fresh(ago(59)));
        assert!(!is_fresh(ago(61)) && !is_fresh(None));
        assert!(!is_fresh(Some(SystemTime::now() + Duration::from_secs(600))));
    }
    #[test]
    fn merge_replaces_and_keeps() {
        let d = temp("merge");
        let (a, b) = (d.join("a"), d.join("b"));
        fs::create_dir_all(a.join("sub")).unwrap(); fs::create_dir_all(&b).unwrap();
        fs::write(a.join("app.exe"), "new").unwrap(); fs::write(a.join("sub/x"), "x").unwrap();
        fs::write(b.join("app.exe"), "old").unwrap(); fs::write(b.join("settings.ini"), "mine").unwrap();
        merge(&a, &b).unwrap();
        assert_eq!(fs::read_to_string(b.join("app.exe")).unwrap(), "new");
        assert_eq!(fs::read_to_string(b.join("settings.ini")).unwrap(), "mine");
        assert_eq!(walk(&b).len(), 3);
        fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn old_installs_move_and_other_files_stay() {
        let d = temp("move");
        let (old, new) = (d.join("old"), d.join("new"));
        for r in ["app", "twice"] { fs::create_dir_all(old.join(r)).unwrap(); fs::write(old.join(r).join(RECORD), "old").unwrap(); }
        fs::create_dir_all(new.join("twice")).unwrap(); fs::write(new.join("twice").join(RECORD), "new").unwrap();
        fs::write(old.join("mine.txt"), "").unwrap(); fs::write(old.join(LIST), "").unwrap();
        move_installs(&old, &new);
        assert!(new.join("app").join(RECORD).is_file() && !old.join("app").exists());
        assert_eq!(fs::read_to_string(new.join("twice").join(RECORD)).unwrap(), "new");
        assert!(old.join("twice").exists() && old.join("mine.txt").exists());
        fs::remove_dir_all(old.join("twice")).unwrap(); fs::remove_file(old.join("mine.txt")).unwrap();
        move_installs(&old, &new);
        assert!(!old.exists());
        move_installs(&new, &new);
        assert!(new.join("app").exists());
        fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn a_failed_merge_puts_everything_back() {
        use std::os::windows::fs::OpenOptionsExt;
        let d = temp("back");
        let (a, b) = (d.join("a"), d.join("b"));
        fs::create_dir_all(&a).unwrap(); fs::create_dir_all(&b).unwrap();
        for n in ["1", "2", "3"] { fs::write(a.join(n), "new").unwrap(); fs::write(b.join(n), "old").unwrap(); }
        let lock = fs::OpenOptions::new().read(true).share_mode(0).open(b.join("2")).unwrap();
        assert!(merge(&a, &b).is_err());
        drop(lock);
        for n in ["1", "2", "3"] { assert_eq!(fs::read_to_string(b.join(n)).unwrap(), "old"); }
        assert_eq!(walk(&b).len(), 3);
        fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn finds_the_program() {
        let d = temp("find");
        fs::create_dir_all(d.join("bin")).unwrap();
        for f in ["bin/Key Finder.exe", "tool.exe", "unins000.exe"] { fs::write(d.join(f), "").unwrap(); }
        assert_eq!(find_program(&d, "key-finder").unwrap().replace('\\', "/"), "bin/Key Finder.exe");
        assert_eq!(find_program(&d, "other").unwrap(), "tool.exe");
        fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn finds_the_page() {
        let d = temp("page");
        fs::create_dir_all(d.join("docs")).unwrap();
        for f in ["manual.html", "docs/index.html", "docs/Key Finder.html"] { fs::write(d.join(f), "").unwrap(); }
        assert_eq!(find_page(&d, "key-finder"), None);
        fs::write(d.join("index.html"), "").unwrap();
        assert_eq!(find_page(&d, "key-finder").unwrap(), "index.html");
        fs::write(d.join("Key Finder.html"), "").unwrap();
        assert_eq!(find_page(&d, "key-finder").unwrap(), "Key Finder.html");
        fs::remove_dir_all(d).unwrap();
    }
}
