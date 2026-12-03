//! Updates from the project's GitHub releases. A release is installed only if
//! its SHA256SUMS.txt carries a valid Ed25519 signature from the author's key
//! (tools/release-sign.swift) and the download matches its checksum, so a file
//! replaced on GitHub, or by anyone in between, is never installed.
//! Same rules as Sources/Updater.swift.
use crate::{fail, Result};
use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};

const REPOSITORY: &str = "mentirosodiyei/PPT-Show-Tools";
/// Public half of the release signing key.
const RELEASE_KEY: &str = "3gayXZS9YvENGojbepLokzqvcMrleqUdcIw/+8+ReaM=";
pub const CHECK_INTERVAL: std::time::Duration = std::time::Duration::from_secs(12 * 3600);
const MAX_DOWNLOAD: u64 = 500 * 1024 * 1024;

#[derive(Clone, Debug)]
pub struct Release {
    pub version: Vec<u64>,
    pub notes: String,
    pub page: String,
    assets: HashMap<String, String>,
}
impl Release {
    pub fn version_text(&self) -> String {
        self.version.iter().map(|v| v.to_string()).collect::<Vec<_>>().join(".")
    }
}

/// A release shown by the screenshot mode, never installed.
pub fn preview(version: &str, notes: &str) -> Release {
    Release { version: parse(version).unwrap_or_default(), notes: notes.into(), page: String::new(), assets: HashMap::new() }
}

/// The test suite points the updater at a local server with its own key;
/// that is only accepted for 127.0.0.1.
fn test_server() -> Option<String> {
    std::env::var("PPTSHOWTOOLS_UPDATE_URL").ok().filter(|u| u.starts_with("http://127.0.0.1:") || u.starts_with("http://127.0.0.1/"))
}
fn api_url() -> String {
    test_server().unwrap_or_else(|| format!("https://api.github.com/repos/{REPOSITORY}/releases?per_page=10"))
}
fn public_key() -> String {
    if test_server().is_some() {
        if let Ok(k) = std::env::var("PPTSHOWTOOLS_UPDATE_KEY") {
            return k;
        }
    }
    RELEASE_KEY.into()
}
pub fn current_version() -> String {
    if test_server().is_some() {
        if let Ok(v) = std::env::var("PPTSHOWTOOLS_VERSION") {
            return v;
        }
    }
    env!("CARGO_PKG_VERSION").into()
}

/// "v0.10.1" → [0, 10, 1].
pub fn parse(tag: &str) -> Option<Vec<u64>> {
    let parts: Vec<Option<u64>> = tag.trim_start_matches(['v', 'V']).split('.').map(|p| p.parse().ok()).collect();
    ((2..=4).contains(&parts.len()) && parts.iter().all(Option::is_some)).then(|| parts.into_iter().flatten().collect())
}
pub fn newer(a: &[u64], b: &[u64]) -> bool {
    for i in 0..a.len().max(b.len()) {
        let (x, y) = (a.get(i).copied().unwrap_or(0), b.get(i).copied().unwrap_or(0));
        if x != y {
            return x > y;
        }
    }
    false
}

/// Only HTTPS from GitHub, or the local test server.
fn allowed(url: &str) -> bool {
    if test_server().is_some() {
        return url.starts_with("http://127.0.0.1:") || url.starts_with("http://127.0.0.1/");
    }
    let Some(rest) = url.strip_prefix("https://") else { return false };
    let host = rest.split(['/', '?', ':']).next().unwrap_or("").to_ascii_lowercase();
    ["github.com", "api.github.com", "objects.githubusercontent.com", "release-assets.githubusercontent.com"].contains(&host.as_str())
}

/// GET with redirects followed by hand, each one checked against `allowed`.
fn fetch(url: &str, limit: u64) -> Result<Vec<u8>> {
    let agent = ureq::AgentBuilder::new().redirects(0).timeout(std::time::Duration::from_secs(120)).build();
    let mut url = url.to_string();
    for _ in 0..6 {
        if !allowed(&url) {
            return fail("Refused to download from an unexpected address.");
        }
        let response = match agent.get(&url).set("User-Agent", &format!("PPTShowTools/{}", current_version())).set("Accept", "application/vnd.github+json").call() {
            Ok(r) => r,
            Err(ureq::Error::Status(code, _)) => return fail(format!("GitHub answered with error {code}.")),
            Err(e) => return fail(format!("Cannot reach GitHub: {e}")),
        };
        if (300..400).contains(&response.status()) {
            url = response.header("Location").map(str::to_string).ok_or_else(|| crate::Error::Fail("Redirect without a destination.".into()))?;
            continue;
        }
        let mut data = vec![];
        response.into_reader().take(limit + 1).read_to_end(&mut data).or_else(|e| fail(format!("Download interrupted: {e}")))?;
        if data.len() as u64 > limit {
            return fail("The download is larger than expected.");
        }
        return Ok(data);
    }
    fail("Too many redirects.")
}

/// The newest published release newer than this app, or None.
pub fn latest() -> Result<Option<Release>> {
    let list: serde_json::Value = serde_json::from_slice(&fetch(&api_url(), 4 * 1024 * 1024)?).or_else(|_| fail("Unexpected answer from GitHub."))?;
    let current = parse(&current_version()).unwrap_or_default();
    let mut best: Option<Release> = None;
    for item in list.as_array().into_iter().flatten() {
        if item["draft"].as_bool() == Some(true) {
            continue;
        }
        let Some(version) = item["tag_name"].as_str().and_then(parse) else { continue };
        if !newer(&version, &current) || best.as_ref().is_some_and(|b| !newer(&version, &b.version)) {
            continue;
        }
        let assets = item["assets"].as_array().into_iter().flatten().filter_map(|a| Some((a["name"].as_str()?.to_string(), a["browser_download_url"].as_str()?.to_string()))).collect();
        best = Some(Release { version, notes: item["body"].as_str().unwrap_or("").into(), page: item["html_url"].as_str().unwrap_or("").into(), assets });
    }
    Ok(best)
}

/// This program's own path, read once at start-up: after a package update
/// replaces the file, Linux reports the running one as deleted.
pub fn app_path() -> &'static Path {
    static PATH: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    PATH.get_or_init(|| {
        let exe = std::env::current_exe().unwrap_or_default();
        std::fs::canonicalize(&exe).unwrap_or(exe)
    })
}

/// How this copy was installed; it decides which file an update downloads.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    WindowsInstaller,
    WindowsPortable,
    /// Linux: .deb or .rpm package (the marker next to the program says which), AppImage, or the portable .tar.gz.
    Deb,
    Rpm,
    AppImage,
    LinuxPortable,
}

pub fn kind() -> Kind {
    // The engine compiled on a Mac stands in for the Windows one in the test suite.
    if cfg!(any(windows, target_os = "macos")) {
        return if crate::reports::installed() { Kind::WindowsInstaller } else { Kind::WindowsPortable };
    }
    if let Ok(k) = std::env::var("PPTSHOWTOOLS_INSTALL_KIND") {
        if test_server().is_some() {
            return match k.as_str() { "deb" => Kind::Deb, "rpm" => Kind::Rpm, "appimage" => Kind::AppImage, _ => Kind::LinuxPortable };
        }
    }
    let marker = app_path().parent().map(|d| d.join(crate::reports::INSTALLED_MARKER));
    match marker.and_then(|m| std::fs::read_to_string(m).ok()).as_deref().map(str::trim) {
        Some("deb") => Kind::Deb,
        Some("rpm") => Kind::Rpm,
        Some("appimage") if std::env::var_os("APPIMAGE").is_some() => Kind::AppImage,
        _ => Kind::LinuxPortable,
    }
}

/// Linux files are named by processor: x86_64 or aarch64 (amd64 or arm64 for .deb).
pub fn asset_name(release: &Release) -> String {
    let v = release.version_text();
    let arch = std::env::consts::ARCH;
    match kind() {
        Kind::WindowsInstaller => format!("PPTShowTools-Setup-{v}.exe"),
        Kind::WindowsPortable => format!("PPTShowTools-{v}-Windows-portable.zip"),
        Kind::Deb => format!("pptshowtools_{v}_{}.deb", if arch == "aarch64" { "arm64" } else { "amd64" }),
        Kind::Rpm => format!("pptshowtools-{v}-1.{arch}.rpm"),
        Kind::AppImage => format!("PPTShowTools-{v}-{arch}.AppImage"),
        Kind::LinuxPortable => format!("PPTShowTools-{v}-Linux-{arch}.tar.gz"),
    }
}

fn verified_checksums(release: &Release) -> Result<HashMap<String, String>> {
    use base64::Engine;
    use ed25519_dalek::{Signature, Verifier, VerifyingKey};
    let (Some(sums_url), Some(sig_url)) = (release.assets.get("SHA256SUMS.txt"), release.assets.get("SHA256SUMS.txt.sig")) else {
        return fail("This release is not signed, so it is not installed automatically.");
    };
    let sums = fetch(sums_url, 1024 * 1024)?;
    let sig_text = String::from_utf8_lossy(&fetch(sig_url, 4096)?).trim().to_string();
    let b64 = base64::engine::general_purpose::STANDARD;
    let key: Option<[u8; 32]> = b64.decode(public_key()).ok().and_then(|k| k.try_into().ok());
    let sig: Option<[u8; 64]> = b64.decode(sig_text).ok().and_then(|s| s.try_into().ok());
    let valid = match (key.and_then(|k| VerifyingKey::from_bytes(&k).ok()), sig) {
        (Some(k), Some(s)) => k.verify(&sums, &Signature::from_bytes(&s)).is_ok(),
        _ => false,
    };
    if !valid {
        return fail("The release's signature is not valid. The update was not installed.");
    }
    Ok(String::from_utf8_lossy(&sums)
        .lines()
        .filter_map(|line| {
            let (hash, name) = line.split_once(' ')?;
            (hash.len() == 64).then(|| (name.trim_start_matches([' ', '*']).trim().to_string(), hash.to_ascii_lowercase()))
        })
        .collect())
}

/// Downloads the right file for this copy and checks it; returns its path in a new temporary folder.
pub fn download(release: &Release, progress: &dyn Fn(String)) -> Result<PathBuf> {
    let name = asset_name(release);
    progress("Checking the release signature…".into());
    let sums = verified_checksums(release)?;
    let (Some(expected), Some(url)) = (sums.get(&name), release.assets.get(&name)) else {
        return fail(format!("This release has no {name}."));
    };
    progress(format!("Downloading {name}…"));
    let data = fetch(url, MAX_DOWNLOAD)?;
    if crate::package::checksum(&data) != *expected {
        return fail("The download does not match the release checksum. The update was not installed.");
    }
    let folder = std::env::temp_dir().join(format!("PPTShowTools-Update-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&folder).or_else(|e| fail(e.to_string()))?;
    let file = folder.join(&name);
    std::fs::write(&file, data).or_else(|e| fail(e.to_string()))?;
    Ok(file)
}

/// Portable copy: the files of the new zip replace those in `folder`. The
/// running exe is renamed aside first (Windows allows renaming it) and the old
/// copy is removed on the next launch.
pub fn install_portable(zip_path: &Path, folder: &Path) -> Result<()> {
    let file = std::fs::File::open(zip_path).or_else(|e| fail(e.to_string()))?;
    let mut zip = zip::ZipArchive::new(file).or_else(|_| fail("The update is not a valid zip file."))?;
    let wanted = ["PPTShowTools.exe", "ffmpeg.exe", "FFMPEG-LICENSE.txt", "FFMPEG-NOTICE.txt"];
    let mut staged = vec![];
    for i in 0..zip.len() {
        let mut entry = zip.by_index(i).or_else(|_| fail("The update is not a valid zip file."))?;
        let name = entry.name().map_err(|_| crate::Error::Fail("Invalid name in the update.".into()))?.to_string();
        let Some(base) = name.strip_prefix("PPT Show Tools/").filter(|b| wanted.contains(b)) else { continue };
        let target = folder.join(format!("{base}.new"));
        let mut out = std::fs::File::create(&target).or_else(|e| fail(format!("Cannot write in {}: {e}", folder.display())))?;
        std::io::copy(&mut (&mut entry).take(MAX_DOWNLOAD), &mut out).or_else(|e| fail(e.to_string()))?;
        staged.push(base.to_string());
    }
    if !staged.iter().any(|s| s == "PPTShowTools.exe") {
        for s in &staged {
            let _ = std::fs::remove_file(folder.join(format!("{s}.new")));
        }
        return fail("The update does not contain PPTShowTools.exe.");
    }
    for name in &staged {
        let (current, new, old) = (folder.join(name), folder.join(format!("{name}.new")), folder.join(format!("{name}.old")));
        let _ = std::fs::remove_file(&old);
        if current.exists() {
            std::fs::rename(&current, &old).or_else(|e| fail(format!("Cannot replace {name}: {e}")))?;
        }
        std::fs::rename(&new, &current).or_else(|e| fail(format!("Cannot replace {name}: {e}")))?;
    }
    Ok(())
}

/// Files of the portable Linux copy.
#[cfg(not(windows))]
pub const LINUX_FILES: [&str; 6] = ["PPTShowTools", "ffmpeg", "libpdfium.so", "FFMPEG-LICENSE.txt", "FFMPEG-NOTICE.txt", "PDFIUM-LICENSE.txt"];

/// Linux: installs the checked download and returns the program to start.
/// Packages are installed with the system's own tool, after the user
/// authorises it (pkexec); an AppImage replaces itself; the portable copy
/// replaces its files.
#[cfg(not(windows))]
pub fn install_linux(file: &Path) -> Result<PathBuf> {
    use std::os::unix::fs::PermissionsExt;
    let system = |names: &[&str]| names.iter().map(PathBuf::from).find(|p| p.is_file());
    match kind() {
        Kind::Deb | Kind::Rpm => {
            let pkexec = system(&["/usr/bin/pkexec", "/bin/pkexec"]).ok_or_else(|| crate::Error::Fail("pkexec is not available to install the package.".into()))?;
            let (tool, args): (Option<PathBuf>, &[&str]) = if kind() == Kind::Deb { (system(&["/usr/bin/dpkg", "/bin/dpkg"]), &["-i"]) } else { (system(&["/usr/bin/rpm", "/bin/rpm"]), &["-U"]) };
            let tool = tool.ok_or_else(|| crate::Error::Fail("The package tool is not available.".into()))?;
            let status = std::process::Command::new(pkexec).arg(tool).args(args).arg(file).status().or_else(|e| fail(format!("Cannot start the installation: {e}")))?;
            if !status.success() {
                return fail("The package was not installed (authorisation cancelled or refused).");
            }
            Ok(app_path().to_path_buf())
        }
        Kind::AppImage => {
            let target = PathBuf::from(std::env::var_os("APPIMAGE").ok_or_else(|| crate::Error::Fail("The AppImage's location is unknown.".into()))?);
            let new = with_name(&target, ".new");
            std::fs::copy(file, &new).or_else(|e| fail(format!("Cannot write next to {}: {e}", target.display())))?;
            std::fs::set_permissions(&new, std::fs::Permissions::from_mode(0o755)).or_else(|e| fail(e.to_string()))?;
            std::fs::rename(&new, &target).or_else(|e| fail(format!("Cannot replace {}: {e}", target.display())))?;
            Ok(target)
        }
        _ => {
            let folder = app_path().parent().ok_or_else(|| crate::Error::Fail("No app folder.".into()))?.to_path_buf();
            install_portable_tar(file, &folder)?;
            Ok(folder.join("PPTShowTools"))
        }
    }
}

#[cfg(not(windows))]
fn with_name(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(suffix);
    path.with_file_name(name)
}

/// Portable Linux copy: the files of the new .tar.gz replace those in `folder`
/// (only regular files with the expected names are taken).
#[cfg(not(windows))]
pub fn install_portable_tar(archive: &Path, folder: &Path) -> Result<()> {
    use std::os::unix::fs::PermissionsExt;
    let tar = ["/usr/bin/tar", "/bin/tar"].iter().map(PathBuf::from).find(|p| p.is_file()).ok_or_else(|| crate::Error::Fail("tar is not available.".into()))?;
    let stage = std::env::temp_dir().join(format!("PPTShowTools-Update-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&stage).or_else(|e| fail(e.to_string()))?;
    let result = (|| {
        let ok = std::process::Command::new(tar).arg("-xzf").arg(archive).arg("-C").arg(&stage).arg("--no-same-owner").status().map(|s| s.success()).unwrap_or(false);
        if !ok {
            return fail("The update is not a valid .tar.gz file.");
        }
        let from = stage.join("PPT Show Tools");
        let staged: Vec<&str> = LINUX_FILES.iter().copied().filter(|n| std::fs::symlink_metadata(from.join(n)).is_ok_and(|m| m.is_file())).collect();
        if !staged.contains(&"PPTShowTools") {
            return fail("The update does not contain PPTShowTools.");
        }
        for name in &staged {
            let new = folder.join(format!("{name}.new"));
            std::fs::copy(from.join(name), &new).or_else(|e| fail(format!("Cannot write in {}: {e}", folder.display())))?;
            let mode = if name.ends_with(".txt") { 0o644 } else { 0o755 };
            std::fs::set_permissions(&new, std::fs::Permissions::from_mode(mode)).or_else(|e| fail(e.to_string()))?;
        }
        for name in &staged {
            std::fs::rename(folder.join(format!("{name}.new")), folder.join(name)).or_else(|e| fail(format!("Cannot replace {name}: {e}")))?;
        }
        Ok(())
    })();
    let _ = std::fs::remove_dir_all(&stage);
    result
}

/// Installed copy: the installer runs silently and opens the new version.
#[cfg(windows)]
pub fn start_installer(setup: &Path) -> Result<()> {
    let mut command = std::process::Command::new(setup);
    command.arg("/S");
    command.spawn().or_else(|e| fail(format!("Cannot start the installer: {e}")))?;
    Ok(())
}

/// Removes the copies left by an update, once the new version runs.
pub fn clean_up() {
    if let Some(dir) = app_path().parent() {
        for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            if entry.file_name().to_string_lossy().ends_with(".old") {
                let _ = std::fs::remove_file(entry.path());
            }
        }
    }
}

/// Short release notes for the update window: Markdown simplified.
pub fn plain_notes(notes: &str) -> String {
    let link = regex::Regex::new(r"\[([^\]]+)\]\([^)]+\)").expect("valid pattern");
    let text = link.replace_all(&notes.replace("**", "").replace('`', ""), "$1").to_string();
    let text: Vec<String> = text.lines().map(|l| if l.starts_with('#') { l.trim_start_matches(['#', ' ']).to_uppercase() } else { l.to_string() }).collect();
    let text = text.join("\n");
    if text.chars().count() > 4000 {
        format!("{}…", text.chars().take(4000).collect::<String>())
    } else {
        text
    }
}
