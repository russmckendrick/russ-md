//! Updates (the plan, section 10).
//!
//! Russ.MD is released as a signed and notarised disk image attached to a GitHub Release,
//! with its SHA-256 in a file beside it, and the Homebrew cask installs that same image
//! (decision 29). So an update is looked for by asking GitHub for the latest release, and
//! there are two ways to take it:
//!
//! - A copy that was downloaded and put in place by hand updates itself: the image is
//!   downloaded, checked against its published checksum, mounted read-only, and the app
//!   inside it is checked (its version, its signature, the team that signed it, and that
//!   macOS would open it) before it is copied beside the installed app and swapped in by
//!   renames. If any of that fails, the installed app is left as it was.
//! - A copy that the cask installed is Homebrew's to update. The app says that a new
//!   version is out and gives the command; it downloads nothing.
//!
//! The network is read by the system's own loader, as for an image added by its address
//! ([`crate::fetch`]), so the app has no HTTP or TLS stack of its own. Everything here
//! blocks, and is called off the main thread.
//!
//! The way an update is put in place follows gpui-updater-core (MIT or Apache-2.0,
//! <https://github.com/AprilNEA/gpui-updater>): mounting the image read-only, copying the
//! new app beside the old one with `ditto` so that the swap is a rename on one volume,
//! checking the signing team with `codesign`, and finding a cask's install under
//! `Caskroom`. No code is copied from it.

use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::Deserialize;
use sha2::{Digest, Sha256};

use crate::fetch::{self, Limits};
use crate::login;
use crate::{Error, Result};

/// The GitHub repository releases are published in.
pub const REPOSITORY: &str = "russmckendrick/russ-md";
/// The page of the latest release, for anyone who would rather download it by hand.
pub const RELEASES_PAGE: &str = "https://github.com/russmckendrick/russ-md/releases/latest";
/// Where the latest release is asked for.
pub const LATEST: &str = "https://api.github.com/repos/russmckendrick/russ-md/releases/latest";
/// The name of the cask in the user's tap.
pub const CASK: &str = "russ-md";
/// What updates a copy that Homebrew installed.
pub const UPGRADE_COMMAND: &str = "brew upgrade --cask russ-md";
/// Where Homebrew lives: on Apple silicon, then on Intel.
pub const BREW_PREFIXES: [&str; 2] = ["/opt/homebrew", "/usr/local"];
/// The app's bundle, as the disk image and the cask name it.
const APP_BUNDLE: &str = "Russ.MD.app";

/// What asking for the latest release may bring back. GitHub's answer is a few kilobytes.
const LOOKUP: Limits = Limits {
    bytes: 2 * 1024 * 1024,
    quiet: 20.0,
    total: 30.0,
};
/// The checksum file is one line.
const CHECKSUM: Limits = Limits {
    bytes: 64 * 1024,
    quiet: 20.0,
    total: 30.0,
};
/// The disk image is about 35 MB. A slow connection is given half an hour.
const IMAGE: Limits = Limits {
    bytes: 400 * 1024 * 1024,
    quiet: 60.0,
    total: 30.0 * 60.0,
};

/// A version as releases are tagged: three whole numbers, as in `v0.1.0`. A tag with
/// anything after them, such as `v0.2.0-beta.1`, is not a version that is offered.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Version {
    pub major: u64,
    pub minor: u64,
    pub patch: u64,
}

impl Version {
    /// The version in `text`, which may start with `v`.
    pub fn parse(text: &str) -> Option<Version> {
        let text = text.trim();
        let text = text.strip_prefix(['v', 'V']).unwrap_or(text);
        let mut parts = text.split('.');
        let mut number = || -> Option<u64> {
            let part = parts.next()?;
            if part.is_empty() || !part.bytes().all(|byte| byte.is_ascii_digit()) {
                return None;
            }
            part.parse().ok()
        };
        let version = Version {
            major: number()?,
            minor: number()?,
            patch: number()?,
        };
        parts.next().is_none().then_some(version)
    }

    /// The version of this build.
    pub fn current() -> Option<Version> {
        Version::parse(env!("CARGO_PKG_VERSION"))
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}

/// One file attached to a release.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Asset {
    pub name: String,
    pub url: String,
    /// In bytes, as GitHub has it.
    pub size: u64,
}

/// The latest release, as far as an update needs it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Release {
    pub version: Version,
    /// The release's page on GitHub, with its notes.
    pub page: String,
    /// The disk image for this Mac.
    pub image: Asset,
    /// The file holding the image's SHA-256. A release without one can be announced but
    /// not installed.
    pub checksum: Option<Asset>,
}

impl Release {
    /// Whether this release is newer than `current`.
    pub fn is_newer_than(&self, current: Version) -> bool {
        self.version > current
    }
}

/// The name the release workflow gives the disk image of `version`.
pub fn image_name(version: Version) -> String {
    format!("Russ.MD-{version}-arm64.dmg")
}

#[derive(Deserialize)]
struct Latest {
    tag_name: String,
    html_url: String,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    assets: Vec<LatestAsset>,
}

#[derive(Deserialize)]
struct LatestAsset {
    name: String,
    browser_download_url: String,
    #[serde(default)]
    size: u64,
}

fn failed(action: &'static str, detail: impl Into<String>) -> Error {
    Error::Update {
        action,
        detail: detail.into(),
    }
}

const LOOK: &str = "look for an update";
const DOWNLOAD: &str = "download the update";
const INSTALL: &str = "install the update";

/// An address a file of an update may be read from: a web address over HTTPS. One on this
/// machine is let through too, which is what the tests serve from.
fn trusted(url: &str) -> bool {
    url.starts_with("https://") || url.starts_with("http://127.0.0.1:")
}

/// Reads GitHub's answer about the latest release.
pub fn read_latest(json: &str) -> Result<Release> {
    let latest: Latest = serde_json::from_str(json)
        .map_err(|error| failed(LOOK, format!("GitHub's answer could not be read: {error}")))?;
    if latest.draft || latest.prerelease {
        return Err(failed(LOOK, "the latest release is not a finished one"));
    }
    let version = Version::parse(&latest.tag_name).ok_or_else(|| {
        failed(
            LOOK,
            format!(
                "the latest release's tag, {}, is not a version",
                latest.tag_name
            ),
        )
    })?;
    let asset = |name: &str| {
        latest
            .assets
            .iter()
            .find(|asset| asset.name == name && trusted(&asset.browser_download_url))
            .map(|asset| Asset {
                name: asset.name.clone(),
                url: asset.browser_download_url.clone(),
                size: asset.size,
            })
    };
    let name = image_name(version);
    let image = asset(&name).ok_or_else(|| {
        failed(
            LOOK,
            format!("the release of {version} has no disk image for this Mac ({name})"),
        )
    })?;
    let checksum = asset(&format!("{name}.sha256"));
    Ok(Release {
        version,
        page: latest.html_url,
        image,
        checksum,
    })
}

/// Asks GitHub for the latest release. Blocks.
pub fn check() -> Result<Release> {
    check_at(LATEST)
}

/// Asks `address` for the latest release, in the form GitHub gives it. Blocks.
pub fn check_at(address: &str) -> Result<Release> {
    let fetched = fetch::get(address, LOOKUP, &mut |_, _| {}).map_err(|error| match error {
        // GitHub answers 404 for a repository with no release, and for one that is
        // private, which is the same thing to anyone outside it.
        Error::Fetch { detail, .. } if detail.contains("404") => {
            failed(LOOK, "no release has been published yet")
        }
        Error::Fetch { detail, .. } => failed(LOOK, detail),
        other => other,
    })?;
    let text = String::from_utf8(fetched.bytes)
        .map_err(|_| failed(LOOK, "GitHub's answer was not text"))?;
    read_latest(&text)
}

/// The SHA-256 for the file `name` in a checksum file: lines of a hash and a name, as
/// `shasum` writes them, or a bare hash. Given as lowercase hex.
pub fn checksum_in(text: &str, name: &str) -> Option<String> {
    text.lines().find_map(|line| {
        let mut words = line.split_whitespace();
        let hash = words.next()?;
        let named = words.next().map(|named| named.trim_start_matches('*'));
        let is_hash = hash.len() == 64 && hash.bytes().all(|byte| byte.is_ascii_hexdigit());
        (is_hash && named.is_none_or(|named| named == name)).then(|| hash.to_ascii_lowercase())
    })
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// Downloads the release's disk image into `folder` and checks it against the checksum
/// published with it, telling `progress` how many bytes have arrived and how many are
/// expected. Returns where the image is. An image that does not match is not kept, and
/// older images in the folder are taken away. Blocks.
pub fn download(
    release: &Release,
    folder: &Path,
    progress: &mut dyn FnMut(u64, Option<u64>),
) -> Result<PathBuf> {
    let checksum = release.checksum.as_ref().ok_or_else(|| {
        failed(
            DOWNLOAD,
            "the release has no checksum to check the download against",
        )
    })?;
    let fetch_error = |error: Error| match error {
        Error::Fetch { detail, .. } => failed(DOWNLOAD, detail),
        other => other,
    };
    let sums = fetch::get(&checksum.url, CHECKSUM, &mut |_, _| {}).map_err(fetch_error)?;
    let expected = checksum_in(&String::from_utf8_lossy(&sums.bytes), &release.image.name)
        .ok_or_else(|| failed(DOWNLOAD, "the release's checksum file could not be read"))?;

    let image = fetch::get(&release.image.url, IMAGE, progress).map_err(fetch_error)?;
    if hex(&Sha256::digest(&image.bytes)) != expected {
        return Err(failed(
            DOWNLOAD,
            "what arrived is not the file the release describes: its checksum does not match",
        ));
    }

    fs::create_dir_all(folder).map_err(|source| Error::io("create", folder, source))?;
    if let Ok(entries) = fs::read_dir(folder) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().is_some_and(|extension| extension == "dmg") {
                let _ = fs::remove_file(path);
            }
        }
    }
    let path = folder.join(&release.image.name);
    crate::fs::write_atomic(&path, &image.bytes)?;
    Ok(path)
}

/// How this copy of the app was installed, which says how it is updated.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Install {
    /// An app bundle that was put in place by hand: it updates itself.
    Direct(PathBuf),
    /// The bundle the Homebrew cask put in place: Homebrew updates it.
    Homebrew(PathBuf),
    /// Not an app bundle: a program run from a build folder.
    NotInstalled,
    /// An app that macOS is running from a temporary copy (App Translocation), as it
    /// does for one opened from its disk image or from Downloads before it was moved.
    /// It has to be moved to Applications before it can be replaced.
    Translocated,
}

impl Install {
    /// Whether a newer release is worth looking for.
    pub fn can_check(&self) -> bool {
        matches!(self, Install::Direct(_) | Install::Homebrew(_))
    }
}

/// How the program at `executable` was installed. `prefixes` are where Homebrew may be:
/// [`BREW_PREFIXES`], or a folder of a test's own.
pub fn install_kind(executable: &Path, prefixes: &[&Path]) -> Install {
    let Some(bundle) = login::bundle_of(executable) else {
        return Install::NotInstalled;
    };
    if login::translocated(&bundle) {
        return Install::Translocated;
    }
    let in_applications = bundle
        .parent()
        .and_then(Path::file_name)
        .is_some_and(|name| name == "Applications");
    if in_applications && prefixes.iter().any(|prefix| cask_installed(prefix)) {
        Install::Homebrew(bundle)
    } else {
        Install::Direct(bundle)
    }
}

/// Whether Homebrew has the cask installed: it keeps a folder for each installed version
/// under `Caskroom/russ-md`, beside a hidden `.metadata`.
fn cask_installed(prefix: &Path) -> bool {
    fs::read_dir(prefix.join("Caskroom").join(CASK)).is_ok_and(|entries| {
        entries
            .flatten()
            .any(|entry| !entry.file_name().to_string_lossy().starts_with('.'))
    })
}

/// Puts the app in the disk image at `image` in place of the bundle at `bundle`, once it
/// has been checked: that it is `version`, that its signature is valid and made by the
/// team that signed the installed app, and that macOS would open it. If anything fails,
/// the installed app is as it was. Blocks.
pub fn install(image: &Path, bundle: &Path, version: Version) -> Result<()> {
    let mount = Mount::attach(image)?;
    let new_app = mount.dir.join(APP_BUNDLE);
    if !new_app.is_dir() {
        return Err(failed(
            INSTALL,
            format!("the disk image holds no {APP_BUNDLE}"),
        ));
    }
    check_app(&new_app, bundle, version)?;
    swap_in(&new_app, bundle)
}

/// The checks the new app has to pass before it replaces the installed one.
fn check_app(new_app: &Path, bundle: &Path, version: Version) -> Result<()> {
    let found = bundle_version(new_app)
        .ok_or_else(|| failed(INSTALL, "the new app's version could not be read"))?;
    if Version::parse(&found) != Some(version) {
        return Err(failed(
            INSTALL,
            format!("the disk image holds version {found}, not {version}"),
        ));
    }
    let verified = run(
        "/usr/bin/codesign",
        &["--verify", "--deep", "--strict"],
        new_app,
    )?;
    if !verified.status.success() {
        return Err(failed(
            INSTALL,
            format!(
                "the new app's signature is not valid: {}",
                said(&verified.stderr)
            ),
        ));
    }
    let team = team_of(bundle).ok_or_else(|| {
        failed(
            INSTALL,
            "the installed app is not signed by a developer, so an update cannot be checked against it",
        )
    })?;
    match team_of(new_app) {
        Some(found) if found == team => {}
        Some(found) => {
            return Err(failed(
                INSTALL,
                format!("the new app is signed by team {found}, not {team}"),
            ));
        }
        None => {
            return Err(failed(INSTALL, "the new app is not signed by a developer"));
        }
    }
    let assessed = run(
        "/usr/sbin/spctl",
        &["--assess", "--type", "execute"],
        new_app,
    )?;
    if !assessed.status.success() {
        return Err(failed(
            INSTALL,
            format!(
                "macOS would not open the new app: {}",
                said(&assessed.stderr)
            ),
        ));
    }
    Ok(())
}

/// Copies `new_app` beside `bundle`, then swaps it in by renames, so that the app is never
/// missing: the old bundle is moved aside, the new one moved in, and the old one deleted.
/// If the new one cannot be moved in, the old one is put back.
pub fn swap_in(new_app: &Path, bundle: &Path) -> Result<()> {
    let (Some(parent), Some(name)) = (bundle.parent(), bundle.file_name()) else {
        return Err(failed(
            INSTALL,
            format!("{} is not an app in a folder", bundle.display()),
        ));
    };
    let name = name.to_string_lossy();
    let staging = parent.join(format!(".{name}.new"));
    let backup = parent.join(format!(".{name}.old"));
    let _ = fs::remove_dir_all(&staging);
    let _ = fs::remove_dir_all(&backup);

    let copied = Command::new("/usr/bin/ditto")
        .arg(new_app)
        .arg(&staging)
        .output()
        .map_err(|error| failed(INSTALL, format!("ditto could not be run: {error}")))?;
    if !copied.status.success() {
        let _ = fs::remove_dir_all(&staging);
        let detail = said(&copied.stderr);
        return Err(failed(
            INSTALL,
            if detail.contains("Permission denied") {
                format!(
                    "this Mac's account cannot write to {}. Download the new version from \
                     its release page and put it in place by hand",
                    parent.display()
                )
            } else {
                format!("the new app could not be copied beside the old one: {detail}")
            },
        ));
    }

    if let Err(source) = fs::rename(bundle, &backup) {
        let _ = fs::remove_dir_all(&staging);
        return Err(Error::io("move the installed app aside", bundle, source));
    }
    if let Err(source) = fs::rename(&staging, bundle) {
        let _ = fs::rename(&backup, bundle);
        let _ = fs::remove_dir_all(&staging);
        return Err(Error::io("move the new app into place", bundle, source));
    }
    let _ = fs::remove_dir_all(&backup);
    Ok(())
}

/// The version an app bundle says it is.
fn bundle_version(app: &Path) -> Option<String> {
    let info = app.join("Contents").join("Info.plist");
    let output = Command::new("/usr/bin/plutil")
        .args(["-extract", "CFBundleShortVersionString", "raw", "-o", "-"])
        .arg(info)
        .output()
        .ok()?;
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).trim().to_owned())
}

/// The team that signed an app, or `None` when it is unsigned or signed ad hoc.
fn team_of(app: &Path) -> Option<String> {
    let output = run("/usr/bin/codesign", &["-dv", "--verbose=2"], app).ok()?;
    // `codesign -d` writes what it found to standard error.
    String::from_utf8_lossy(&output.stderr)
        .lines()
        .find_map(|line| line.strip_prefix("TeamIdentifier="))
        .map(str::trim)
        .filter(|team| !team.is_empty() && *team != "not set")
        .map(str::to_owned)
}

fn run(program: &str, args: &[&str], path: &Path) -> Result<std::process::Output> {
    Command::new(program)
        .args(args)
        .arg(path)
        .output()
        .map_err(|error| failed(INSTALL, format!("{program} could not be run: {error}")))
}

/// What a command said, on one line.
fn said(output: &[u8]) -> String {
    let text = String::from_utf8_lossy(output);
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if text.is_empty() {
        "it gave no reason".to_owned()
    } else {
        text
    }
}

/// A disk image mounted read-only, which is detached when this is dropped.
struct Mount {
    dir: PathBuf,
}

impl Mount {
    fn attach(image: &Path) -> Result<Mount> {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |since| since.as_nanos());
        let dir =
            std::env::temp_dir().join(format!("russmd-update-{}-{stamp}", std::process::id()));
        let output = Command::new("/usr/bin/hdiutil")
            .args([
                "attach",
                "-nobrowse",
                "-readonly",
                "-noautoopen",
                "-mountpoint",
            ])
            .arg(&dir)
            .arg(image)
            .output()
            .map_err(|error| failed(INSTALL, format!("hdiutil could not be run: {error}")))?;
        if !output.status.success() {
            let _ = fs::remove_dir_all(&dir);
            return Err(failed(
                INSTALL,
                format!(
                    "the disk image could not be opened: {}",
                    said(&output.stderr)
                ),
            ));
        }
        Ok(Mount { dir })
    }
}

impl Drop for Mount {
    fn drop(&mut self) {
        let _ = Command::new("/usr/bin/hdiutil")
            .args(["detach", "-force"])
            .arg(&self.dir)
            .output();
        let _ = fs::remove_dir(&self.dir);
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use crate::fetch::tests::serve;

    fn version(text: &str) -> Version {
        Version::parse(text).unwrap()
    }

    fn latest(tag: &str, assets: &[&str]) -> String {
        let assets: Vec<String> = assets
            .iter()
            .map(|name| {
                format!(
                    r#"{{"name": "{name}", "size": 35000000, "browser_download_url": "https://github.com/{REPOSITORY}/releases/download/{tag}/{name}"}}"#
                )
            })
            .collect();
        format!(
            r#"{{"tag_name": "{tag}", "html_url": "https://github.com/{REPOSITORY}/releases/tag/{tag}", "draft": false, "prerelease": false, "assets": [{}]}}"#,
            assets.join(", ")
        )
    }

    #[test]
    fn a_version_is_three_whole_numbers() {
        assert_eq!(
            Version::parse("v0.1.2"),
            Some(Version {
                major: 0,
                minor: 1,
                patch: 2
            })
        );
        assert_eq!(Version::parse(" 1.20.3 "), Some(version("1.20.3")));
        for refused in [
            "",
            "v",
            "1",
            "1.2",
            "1.2.3.4",
            "1.2.x",
            "1.2.3-beta.1",
            "1..3",
            "-1.2.3",
        ] {
            assert_eq!(Version::parse(refused), None, "{refused}");
        }
        assert_eq!(version("v0.0.3").to_string(), "0.0.3");
        assert!(Version::current().is_some());
    }

    #[test]
    fn versions_are_ordered_by_number_not_by_text() {
        assert!(version("0.0.10") > version("0.0.9"));
        assert!(version("0.1.0") > version("0.0.99"));
        assert!(version("1.0.0") > version("0.9.9"));
        assert_eq!(version("v1.2.3"), version("1.2.3"));
    }

    #[test]
    fn the_latest_release_gives_its_image_and_checksum() {
        let json = latest(
            "v0.1.0",
            &[
                "Russ.MD-0.1.0-arm64.dmg",
                "Russ.MD-0.1.0-arm64.dmg.sha256",
                "notes.txt",
            ],
        );
        let release = read_latest(&json).unwrap();
        assert_eq!(release.version, version("0.1.0"));
        assert_eq!(
            release.page,
            "https://github.com/russmckendrick/russ-md/releases/tag/v0.1.0"
        );
        assert_eq!(release.image.name, "Russ.MD-0.1.0-arm64.dmg");
        assert_eq!(release.image.size, 35_000_000);
        assert!(
            release
                .image
                .url
                .ends_with("/v0.1.0/Russ.MD-0.1.0-arm64.dmg")
        );
        assert_eq!(
            release.checksum.unwrap().name,
            "Russ.MD-0.1.0-arm64.dmg.sha256"
        );
        assert!(read_latest(&json).unwrap().is_newer_than(version("0.0.3")));
        assert!(!read_latest(&json).unwrap().is_newer_than(version("0.1.0")));
    }

    #[test]
    fn a_release_without_a_checksum_can_be_announced_but_not_downloaded() {
        let release = read_latest(&latest("v0.1.0", &["Russ.MD-0.1.0-arm64.dmg"])).unwrap();
        assert_eq!(release.checksum, None);
        let folder = tempfile::tempdir().unwrap();
        let error = download(&release, folder.path(), &mut |_, _| {}).unwrap_err();
        assert!(error.to_string().contains("no checksum"), "{error}");
        assert_eq!(fs::read_dir(folder.path()).unwrap().count(), 0);
    }

    #[test]
    fn a_release_that_cannot_be_used_is_reported() {
        let error = read_latest(&latest("v0.1.0", &["Russ.MD-0.1.0-x86_64.dmg"])).unwrap_err();
        assert!(
            error.to_string().contains("no disk image for this Mac"),
            "{error}"
        );
        let error = read_latest(&latest("nightly", &[])).unwrap_err();
        assert!(error.to_string().contains("not a version"), "{error}");
        let error = read_latest("<html>").unwrap_err();
        assert!(error.to_string().contains("could not be read"), "{error}");
        let draft = latest("v0.1.0", &["Russ.MD-0.1.0-arm64.dmg"])
            .replace(r#""prerelease": false"#, r#""prerelease": true"#);
        assert!(read_latest(&draft).is_err());
        // An asset that would be downloaded over plain HTTP is not offered.
        let plain = latest("v0.1.0", &["Russ.MD-0.1.0-arm64.dmg"]).replace("https://", "http://");
        assert!(read_latest(&plain).is_err());
    }

    #[test]
    fn a_checksum_is_read_as_shasum_writes_it() {
        let hash = "a".repeat(64);
        let upper = "B".repeat(64);
        assert_eq!(
            checksum_in(
                &format!("{hash}  Russ.MD-0.1.0-arm64.dmg\n"),
                "Russ.MD-0.1.0-arm64.dmg"
            ),
            Some(hash.clone())
        );
        assert_eq!(
            checksum_in(
                &format!("{upper} *Russ.MD-0.1.0-arm64.dmg"),
                "Russ.MD-0.1.0-arm64.dmg"
            ),
            Some("b".repeat(64))
        );
        assert_eq!(
            checksum_in(&format!("{hash}\n"), "any.dmg"),
            Some(hash.clone())
        );
        assert_eq!(
            checksum_in(
                &format!("{upper}  other.dmg\n{hash}  Russ.MD-0.1.0-arm64.dmg\n"),
                "Russ.MD-0.1.0-arm64.dmg"
            ),
            Some(hash.clone())
        );
        assert_eq!(
            checksum_in(&format!("{hash}  other.dmg"), "Russ.MD-0.1.0-arm64.dmg"),
            None
        );
        assert_eq!(checksum_in("abc  Russ.MD.dmg", "Russ.MD.dmg"), None);
        assert_eq!(checksum_in("", "Russ.MD.dmg"), None);
    }

    /// A folder laid out as an installed app's: `<root>/Applications/Russ.MD.app`.
    fn app_in(root: &Path, folder: &str) -> PathBuf {
        let bundle = root.join(folder).join(APP_BUNDLE);
        fs::create_dir_all(bundle.join("Contents").join("MacOS")).unwrap();
        bundle
    }

    #[test]
    fn a_copy_the_cask_installed_is_left_to_homebrew() {
        let root = tempfile::tempdir().unwrap();
        let bundle = app_in(root.path(), "Applications");
        let executable = bundle.join("Contents/MacOS/russmd");
        let brew = root.path().join("brew");
        let prefixes = [brew.as_path()];

        // No Homebrew, or Homebrew without the cask: the app updates itself.
        assert_eq!(
            install_kind(&executable, &prefixes),
            Install::Direct(bundle.clone())
        );
        fs::create_dir_all(brew.join("Caskroom/other/1.0")).unwrap();
        fs::create_dir_all(brew.join("Caskroom/russ-md/.metadata")).unwrap();
        assert_eq!(
            install_kind(&executable, &prefixes),
            Install::Direct(bundle.clone())
        );

        // The cask is installed: Homebrew updates the copy in Applications.
        fs::create_dir_all(brew.join("Caskroom/russ-md/0.0.3")).unwrap();
        assert_eq!(
            install_kind(&executable, &prefixes),
            Install::Homebrew(bundle.clone())
        );
        assert!(install_kind(&executable, &prefixes).can_check());

        // But not a copy somewhere else.
        let elsewhere = app_in(root.path(), "Downloads");
        assert_eq!(
            install_kind(&elsewhere.join("Contents/MacOS/russmd"), &prefixes),
            Install::Direct(elsewhere)
        );
    }

    #[test]
    fn a_program_outside_a_bundle_or_translocated_is_not_updated() {
        let prefixes: [&Path; 0] = [];
        assert_eq!(
            install_kind(
                Path::new("/Users/me/russ-md/target/debug/russmd"),
                &prefixes
            ),
            Install::NotInstalled
        );
        let translocated = Path::new(
            "/private/var/folders/x/T/AppTranslocation/ABC/d/Russ.MD.app/Contents/MacOS/russmd",
        );
        assert_eq!(install_kind(translocated, &prefixes), Install::Translocated);
        assert!(!Install::NotInstalled.can_check());
        assert!(!Install::Translocated.can_check());
    }

    #[test]
    fn the_new_app_is_swapped_in_and_nothing_is_left_beside_it() {
        let root = tempfile::tempdir().unwrap();
        let bundle = app_in(root.path(), "Applications");
        fs::write(bundle.join("Contents/MacOS/russmd"), "old").unwrap();
        fs::write(bundle.join("Contents/stale"), "only in the old one").unwrap();
        let new_app = app_in(root.path(), "image");
        fs::write(new_app.join("Contents/MacOS/russmd"), "new").unwrap();

        swap_in(&new_app, &bundle).unwrap();
        assert_eq!(
            fs::read_to_string(bundle.join("Contents/MacOS/russmd")).unwrap(),
            "new"
        );
        assert!(!bundle.join("Contents/stale").exists());
        let beside: Vec<_> = fs::read_dir(root.path().join("Applications"))
            .unwrap()
            .flatten()
            .map(|entry| entry.file_name())
            .collect();
        assert_eq!(beside, [APP_BUNDLE]);
        // The new app was copied, not moved.
        assert!(new_app.join("Contents/MacOS/russmd").exists());
    }

    #[cfg(unix)]
    #[test]
    fn a_folder_that_cannot_be_written_leaves_the_installed_app_alone() {
        use std::os::unix::fs::PermissionsExt;
        let root = tempfile::tempdir().unwrap();
        let bundle = app_in(root.path(), "Applications");
        fs::write(bundle.join("Contents/MacOS/russmd"), "old").unwrap();
        let new_app = app_in(root.path(), "image");
        fs::write(new_app.join("Contents/MacOS/russmd"), "new").unwrap();

        let applications = root.path().join("Applications");
        fs::set_permissions(&applications, fs::Permissions::from_mode(0o555)).unwrap();
        let result = swap_in(&new_app, &bundle);
        fs::set_permissions(&applications, fs::Permissions::from_mode(0o755)).unwrap();

        let error = result.unwrap_err();
        assert!(error.to_string().contains("cannot write to"), "{error}");
        assert_eq!(
            fs::read_to_string(bundle.join("Contents/MacOS/russmd")).unwrap(),
            "old"
        );
        assert_eq!(fs::read_dir(&applications).unwrap().count(), 1);
    }

    /// A disk image holding an unsigned `Russ.MD.app` of `version`.
    #[cfg(target_os = "macos")]
    fn unsigned_image(root: &Path, version: &str) -> PathBuf {
        let payload = root.join("payload");
        let app = app_in(&payload, "");
        fs::write(app.join("Contents/MacOS/russmd"), "#!/bin/sh\n").unwrap();
        fs::write(
            app.join("Contents/Info.plist"),
            format!(
                r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleExecutable</key><string>russmd</string>
<key>CFBundleIdentifier</key><string>md.russ.RussMD.test</string>
<key>CFBundleShortVersionString</key><string>{version}</string>
</dict></plist>
"#
            ),
        )
        .unwrap();
        let image = root.join("update.dmg");
        let status = Command::new("/usr/bin/hdiutil")
            .args(["create", "-quiet", "-fs", "HFS+", "-srcfolder"])
            .arg(&payload)
            .arg(&image)
            .status()
            .unwrap();
        assert!(status.success(), "hdiutil create failed");
        image
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn an_unsigned_update_is_refused_and_the_installed_app_kept() {
        let root = tempfile::tempdir().unwrap();
        let image = unsigned_image(root.path(), "0.1.0");
        let bundle = app_in(root.path(), "Applications");
        fs::write(bundle.join("Contents/MacOS/russmd"), "old").unwrap();

        // The wrong version is caught first.
        let error = install(&image, &bundle, version("0.2.0")).unwrap_err();
        assert!(
            error.to_string().contains("holds version 0.1.0, not 0.2.0"),
            "{error}"
        );
        // Then the missing signature.
        let error = install(&image, &bundle, version("0.1.0")).unwrap_err();
        assert!(error.to_string().contains("signature"), "{error}");

        assert_eq!(
            fs::read_to_string(bundle.join("Contents/MacOS/russmd")).unwrap(),
            "old"
        );
        assert_eq!(
            fs::read_dir(root.path().join("Applications"))
                .unwrap()
                .count(),
            1
        );
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn a_file_that_is_not_a_disk_image_is_refused() {
        let root = tempfile::tempdir().unwrap();
        let image = root.path().join("update.dmg");
        fs::write(&image, "not a disk image").unwrap();
        let bundle = app_in(root.path(), "Applications");
        let error = install(&image, &bundle, version("0.1.0")).unwrap_err();
        assert!(error.to_string().contains("could not be opened"), "{error}");
        assert!(bundle.exists());
    }

    /// Installs a real signed and notarised disk image over a copy of the app taken from
    /// it, which is signed by the same team. Run by hand, with the image's path in
    /// `RUSSMD_SIGNED_DMG`: `cargo test -p russmd-core -- --ignored signed`.
    #[cfg(target_os = "macos")]
    #[test]
    #[ignore = "needs a signed disk image named in RUSSMD_SIGNED_DMG"]
    fn a_signed_update_is_installed() {
        let image = PathBuf::from(std::env::var("RUSSMD_SIGNED_DMG").unwrap());
        let root = tempfile::tempdir().unwrap();
        let applications = root.path().join("Applications");
        fs::create_dir_all(&applications).unwrap();
        let bundle = applications.join(APP_BUNDLE);
        let found = {
            let mount = Mount::attach(&image).unwrap();
            let app = mount.dir.join(APP_BUNDLE);
            let status = Command::new("/usr/bin/ditto")
                .arg(&app)
                .arg(&bundle)
                .status()
                .unwrap();
            assert!(status.success());
            bundle_version(&app).unwrap()
        };
        fs::write(bundle.join("Contents/marker"), "the old copy").unwrap();
        install(&image, &bundle, version(&found)).unwrap();
        assert!(!bundle.join("Contents/marker").exists());
        assert_eq!(bundle_version(&bundle).unwrap(), found);
        assert!(team_of(&bundle).is_some());
        assert_eq!(fs::read_dir(&applications).unwrap().count(), 1);
    }

    /// The whole of it against GitHub: finds the latest release, downloads its image,
    /// checks it against the published checksum, and installs it over a copy of the app
    /// taken from that image, in a temporary folder. Run by hand:
    /// `cargo test -p russmd-core -- --ignored published`.
    #[cfg(target_os = "macos")]
    #[test]
    #[ignore = "reads the network and downloads the latest release"]
    fn the_published_release_is_found_downloaded_and_installed() {
        let release = check().unwrap();
        assert!(release.checksum.is_some());
        let root = tempfile::tempdir().unwrap();
        let mut heard = 0;
        let image = download(
            &release,
            &root.path().join("Updates"),
            &mut |received, _| {
                heard = heard.max(received);
            },
        )
        .unwrap();
        assert!(heard > 0);
        let applications = root.path().join("Applications");
        fs::create_dir_all(&applications).unwrap();
        let bundle = applications.join(APP_BUNDLE);
        {
            let mount = Mount::attach(&image).unwrap();
            let status = Command::new("/usr/bin/ditto")
                .arg(mount.dir.join(APP_BUNDLE))
                .arg(&bundle)
                .status()
                .unwrap();
            assert!(status.success());
        }
        fs::write(bundle.join("Contents/marker"), "the old copy").unwrap();
        install(&image, &bundle, release.version).unwrap();
        assert!(!bundle.join("Contents/marker").exists());
        assert_eq!(
            bundle_version(&bundle).unwrap(),
            release.version.to_string()
        );
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn the_latest_release_is_asked_for_and_read() {
        let json = latest("v9.0.0", &["Russ.MD-9.0.0-arm64.dmg"]);
        let (base, server) = serve(
            "200 OK",
            "Content-Type: application/json\r\n",
            json.into_bytes(),
        );
        let release = check_at(&format!("{base}/repos/{REPOSITORY}/releases/latest")).unwrap();
        assert_eq!(release.version, version("9.0.0"));
        let asked = server.join().unwrap();
        assert!(
            asked.starts_with(&format!("GET /repos/{REPOSITORY}/releases/latest HTTP/1.1")),
            "{asked}"
        );
        assert!(!asked.to_lowercase().contains("cookie:"), "{asked}");
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn no_release_is_said_plainly() {
        let (base, server) = serve(
            "404 Not Found",
            "",
            b"{\"message\": \"Not Found\"}".to_vec(),
        );
        let error = check_at(&format!("{base}/latest")).unwrap_err();
        assert_eq!(
            error.to_string(),
            "could not look for an update: no release has been published yet"
        );
        server.join().unwrap();
    }

    /// A release whose files are served from this machine.
    #[cfg(target_os = "macos")]
    fn served(image: Vec<u8>, sums: String) -> (Release, Vec<std::thread::JoinHandle<String>>) {
        let name = image_name(version("9.0.0"));
        let (sums_base, sums_server) = serve("200 OK", "", sums.into_bytes());
        let (image_base, image_server) = serve("200 OK", "", image);
        let release = Release {
            version: version("9.0.0"),
            page: RELEASES_PAGE.to_owned(),
            image: Asset {
                name: name.clone(),
                url: format!("{image_base}/{name}"),
                size: 0,
            },
            checksum: Some(Asset {
                name: format!("{name}.sha256"),
                url: format!("{sums_base}/{name}.sha256"),
                size: 0,
            }),
        };
        (release, vec![sums_server, image_server])
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn a_download_is_checked_and_kept_in_the_updates_folder() {
        let bytes = b"pretend this is a disk image".to_vec();
        let sums = format!(
            "{}  {}\n",
            hex(&Sha256::digest(&bytes)),
            image_name(version("9.0.0"))
        );
        let (release, servers) = served(bytes.clone(), sums);
        let folder = tempfile::tempdir().unwrap();
        fs::write(
            folder.path().join("Russ.MD-8.0.0-arm64.dmg"),
            "an older one",
        )
        .unwrap();

        let mut heard = 0;
        let path = download(&release, folder.path(), &mut |received, _| {
            heard = heard.max(received);
        })
        .unwrap();
        assert_eq!(path, folder.path().join("Russ.MD-9.0.0-arm64.dmg"));
        assert_eq!(fs::read(&path).unwrap(), bytes);
        assert_eq!(fs::read_dir(folder.path()).unwrap().count(), 1);
        for server in servers {
            server.join().unwrap();
        }
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn a_download_that_does_not_match_its_checksum_is_not_kept() {
        let sums = format!("{}  {}\n", "0".repeat(64), image_name(version("9.0.0")));
        let (release, servers) = served(b"something else".to_vec(), sums);
        let folder = tempfile::tempdir().unwrap();
        let error = download(&release, folder.path(), &mut |_, _| {}).unwrap_err();
        assert!(
            error.to_string().contains("checksum does not match"),
            "{error}"
        );
        assert_eq!(fs::read_dir(folder.path()).unwrap().count(), 0);
        for server in servers {
            server.join().unwrap();
        }
    }
}
