//! What the Slop-Jamz organization has on GitHub, and what to download for each repo.
use serde::{Deserialize, Serialize};
use std::time::Duration;

pub const ORG: &str = "Slop-Jamz";
/// This program's own repo: it updates itself, so it isn't in the menu.
const OWN: &str = "slop-jamz-dashboard";

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Repo {
    pub name: String,
    pub description: Option<String>,
    pub html_url: String,
    pub default_branch: String,
    pub pushed_at: Option<String>,
    /// Newest first, drafts left out.
    #[serde(default)]
    pub releases: Vec<Release>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Release {
    pub tag_name: String,
    pub body: Option<String>,
    #[serde(default)]
    pub draft: bool,
    #[serde(default)]
    pub prerelease: bool,
    pub published_at: Option<String>,
    #[serde(default)]
    pub assets: Vec<Asset>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Asset {
    pub name: String,
    pub size: u64,
    /// "sha256:..."
    pub digest: Option<String>,
    pub browser_download_url: String,
}

/// What installing a repo means.
#[derive(Clone, Debug)]
pub enum Plan {
    /// One Windows download: an exe, a zip or an installer.
    App(Release, Asset),
    /// A release without a Windows program (a mod, for example): all of its files.
    Files(Release),
    /// No downloads published: the source code.
    Source,
}

impl Repo {
    pub fn plan(&self) -> Plan {
        let latest = self.releases.iter().find(|r| !r.prerelease).or(self.releases.first());
        let Some(r) = latest else { return Plan::Source };
        if let Some(a) = pick(&r.assets) { return Plan::App(r.clone(), a.clone()); }
        if r.assets.iter().any(|a| !is_metadata(&a.name)) { return Plan::Files(r.clone()); }
        Plan::Source
    }
    /// Identifies the newest version: a release tag, or the last push for source code.
    pub fn latest(&self) -> String {
        match self.plan() {
            Plan::App(r, _) | Plan::Files(r) => r.tag_name,
            Plan::Source => self.pushed_at.clone().unwrap_or_default(),
        }
    }
}

/// Files that describe a release rather than being part of it.
pub fn is_metadata(name: &str) -> bool {
    let n = name.to_lowercase();
    [".json", ".sha256", ".sig", ".asc", ".pdb", ".yml", ".blockmap"].iter().any(|e| n.ends_with(e))
}

/// The best file for 64-bit Windows: a plain exe, then a zip, then an installer.
fn pick(assets: &[Asset]) -> Option<&Asset> {
    assets.iter().filter_map(|a| {
        let n = a.name.to_lowercase();
        if ["linux", "macos", "darwin", "osx", "android", "arm64", "aarch64", "source"].iter().any(|w| n.contains(w)) { return None; }
        let score = if n.ends_with(".exe") { if is_installer(&n) { 2 } else { 0 } } else if n.ends_with(".zip") { 1 } else if n.ends_with(".msi") { 3 } else { return None };
        Some((score, a))
    }).min_by_key(|x| x.0).map(|x| x.1)
}

pub fn is_installer(name: &str) -> bool {
    let n = name.to_lowercase();
    n.ends_with(".msi") || n.ends_with(".exe") && (n.contains("setup") || n.contains("installer"))
}

/// SLOPJAMZ_API points a test at another server.
pub fn api() -> String { std::env::var("SLOPJAMZ_API").unwrap_or_else(|_| "https://api.github.com".into()) }

pub fn agent(timeout: u64) -> ureq::Agent {
    use ureq::tls::{RootCerts, TlsConfig, TlsProvider};
    ureq::Agent::config_builder()
        .tls_config(TlsConfig::builder().provider(TlsProvider::NativeTls).root_certs(RootCerts::PlatformVerifier).build())
        .timeout_connect(Some(Duration::from_secs(15)))
        .timeout_global(Some(Duration::from_secs(timeout)))
        .user_agent("slop-jamz-dashboard")
        .build().into()
}

pub fn explain(e: ureq::Error) -> String {
    match e {
        ureq::Error::StatusCode(403 | 429) => "GitHub allows 60 lookups an hour and they're used up. Try again later".into(),
        ureq::Error::StatusCode(404) => "not found on GitHub".into(),
        ureq::Error::HostNotFound | ureq::Error::ConnectionFailed | ureq::Error::Io(_) => "can't reach GitHub. Check your internet connection".into(),
        e => e.to_string(),
    }
}

fn get<T: serde::de::DeserializeOwned>(path: &str) -> Result<T, String> {
    let mut r = agent(30).get(format!("{}{path}", api())).header("Accept", "application/vnd.github+json").call().map_err(explain)?;
    let text = r.body_mut().with_config().limit(20 << 20).read_to_string().map_err(explain)?;
    serde_json::from_str(&text).map_err(|e| format!("unexpected answer from GitHub: {e}"))
}

pub fn fetch() -> Result<Vec<Repo>, String> {
    let mut repos: Vec<Repo> = Vec::new();
    for page in 1.. {
        let part: Vec<Repo> = get(&format!("/orgs/{ORG}/repos?per_page=100&sort=pushed&page={page}"))?;
        let n = part.len();
        repos.extend(part);
        if n < 100 { break; }
    }
    // ".github" holds the organization's profile page, nothing to install
    repos.retain(|r| !r.name.starts_with('.') && r.name != OWN && safe_name(&r.name));
    for r in &mut repos {
        r.releases = get(&format!("/repos/{ORG}/{}/releases?per_page=30", r.name))?;
        r.releases.retain(|x| !x.draft);
    }
    Ok(repos)
}

/// Names become folder and file names, so nothing that could point elsewhere.
pub fn safe_name(n: &str) -> bool {
    !n.is_empty() && !n.starts_with('.') && !n.ends_with(['.', ' ']) && !n.chars().any(|c| c.is_control() || "<>:\"/\\|?*".contains(c))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn rel(tag: &str, pre: bool, names: &[&str]) -> Release {
        Release { tag_name: tag.into(), prerelease: pre, assets: names.iter().map(|n| Asset { name: n.to_string(), ..Default::default() }).collect(), ..Default::default() }
    }
    fn picked(names: &[&str]) -> String {
        match (Repo { releases: vec![rel("v1", false, names)], ..Default::default() }).plan() {
            Plan::App(_, a) => a.name, Plan::Files(_) => "files".into(), Plan::Source => "source".into(),
        }
    }
    #[test]
    fn picks_the_windows_download() {
        assert_eq!(picked(&["update.json", "HQ-ScreenShare.exe"]), "HQ-ScreenShare.exe");
        assert_eq!(picked(&["a-setup.exe", "a-linux.zip", "a-win64.zip"]), "a-win64.zip");
        assert_eq!(picked(&["a.msi"]), "a.msi");
        assert_eq!(picked(&["mod-1.0.jar"]), "files");
        assert_eq!(picked(&["update.json"]), "source");
    }
    #[test]
    fn stable_beats_newer_prerelease() {
        let mut r = Repo { releases: vec![rel("v2-beta", true, &["a.exe"]), rel("v1", false, &["a.exe"])], ..Default::default() };
        assert_eq!(r.latest(), "v1");
        r.releases.pop();
        assert_eq!(r.latest(), "v2-beta");
    }
    #[test]
    fn names_cannot_escape() {
        assert!(safe_name("HQ-ScreenShare.exe"));
        for n in ["..", "../x", "a\\b", "C:x", "", "x."] { assert!(!safe_name(n), "{n}"); }
    }
}
