//! Self-update: finds the newest published release, verifies its signed
//! manifest, downloads the artifact for this platform and installs it (see
//! `docs/updates.md`).
//!
//! The check sends one request to GitHub with no user data. Nothing runs
//! unless the user asks (Check for Updates) or turned on the daily check.

pub mod install;
pub mod manifest;

/// The artifact download, with progress. An implementation detail of
/// [`install::stage`], not part of the public API.
pub(crate) mod download;

use anyhow::{anyhow, bail, Context, Result};
use serde::Deserialize;
use std::path::Path;
use std::process::Command;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use crate::net_import::run_captured;
use crate::progress::{DownloadPhase, NetworkDownloadProgress, ProgressCallback};

/// The newest published (not draft, not pre-release) release.
const LATEST_URL: &str = "https://api.github.com/repos/raysca/lumina/releases/latest";
/// Every release, newest first. The preview channel reads this, because
/// GitHub's "latest release" skips pre-releases.
const RELEASES_API_URL: &str = "https://api.github.com/repos/raysca/lumina/releases";
/// Longest the release lookup may take.
const CHECK_TIMEOUT: Duration = Duration::from_secs(30);
/// Longest a small download (the manifest, its signature) may take.
const MANIFEST_TIMEOUT: Duration = Duration::from_secs(60);
/// Shown when the lookup fails; the reason goes to the log.
pub const CHECK_FAILED: &str =
    "Lumina couldn't check for updates. Check your connection and try again.";
/// Shown when a release has no download this platform can install.
pub const NO_DOWNLOAD: &str =
    "This update can't be installed automatically. Download it from the release page.";
/// Shown when this build has no release to be updated to.
///
/// The stable channel looks for full releases and the preview channel for
/// any, so the wording has to fit both: a signed build has nothing to take
/// while only pre-releases are published, and a preview build has nothing
/// to take while nothing at all is published.
pub const NO_RELEASE: &str = "There's no Lumina release to update to yet.";
/// Shown when the user stopped the download.
pub const CANCELLED: &str = "The update was cancelled.";
/// The project's releases page, offered when there is nothing to install.
pub const RELEASES_URL: &str = "https://github.com/raysca/lumina/releases";
/// Marks the HTTP status in curl's output; the body comes before it.
const STATUS_MARKER: &str = "LUMINA_HTTP_STATUS:";

/// The error `fetch_latest` returns when GitHub has no full release.
///
/// GitHub answers 404 for `releases/latest` when every release is a
/// pre-release or a draft. That is not a connection problem, and the user
/// must not be told to check their connection: the UI matches this type,
/// never the message text.
#[derive(Debug)]
pub struct NoRelease;

impl std::fmt::Display for NoRelease {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(NO_RELEASE)
    }
}

impl std::error::Error for NoRelease {}

/// Which releases the updater may offer.
///
/// A build with a Developer ID to pin takes the **stable** channel: GitHub's
/// "latest release" skips pre-releases, so it only ever sees full releases,
/// and those are Developer ID signed and notarized (the release workflow
/// publishes a full release only then).
///
/// A build with **no** Developer ID to pin — a preview — also sees the
/// pre-releases, because until the project is signed a pre-release is the
/// only kind of release there is, and a preview that can never update
/// itself is a dead end.
///
/// The channels cannot cross: a signed build refuses an ad-hoc update at
/// install time, whatever it was offered (see
/// [`install::designated_requirement`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Channel {
    /// Full releases only.
    Stable,
    /// Full releases and pre-releases.
    Preview,
}

/// A published release: its files, and the version and page the tag names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Release {
    /// `1.2.3`, without the tag's `v`.
    pub version: String,
    /// The release's web page, for a manual download.
    pub page_url: String,
    /// Every HTTPS asset the release attaches, by name.
    pub assets: Vec<Asset>,
}

impl Release {
    pub fn asset(&self, name: &str) -> Option<&Asset> {
        self.assets.iter().find(|asset| asset.name == name)
    }

    /// The signed manifest every platform verifies.
    pub fn manifest(&self) -> Option<&Asset> {
        self.asset(manifest::MANIFEST_NAME)
    }

    pub fn manifest_signature(&self) -> Option<&Asset> {
        self.asset(manifest::SIGNATURE_NAME)
    }
}

/// One downloadable file of a release.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Asset {
    pub name: String,
    pub url: String,
    /// The file's size in bytes, as GitHub reports it. Used for the
    /// download's progress bar only: the manifest's SHA-256 is what proves
    /// the file is the right one.
    pub size: u64,
}

#[derive(Deserialize)]
struct GhRelease {
    tag_name: String,
    html_url: String,
    #[serde(default)]
    assets: Vec<GhAsset>,
}

#[derive(Deserialize)]
struct GhAsset {
    name: String,
    browser_download_url: String,
    /// Missing on an asset GitHub has not sized yet; the progress bar then
    /// shows bytes without a percentage.
    #[serde(default)]
    size: u64,
}

/// Asks GitHub for the newest release this build may be offered.
pub fn fetch_latest(
    channel: Channel,
    cancel: &AtomicBool,
    progress: &ProgressCallback,
) -> Result<Release> {
    progress(NetworkDownloadProgress::new(
        DownloadPhase::Connecting,
        "Checking for updates",
    ));
    match channel {
        Channel::Stable => fetch_one(LATEST_URL, cancel),
        // The list, so a pre-release is visible. A 404 here means the
        // project has published nothing at all, which is the same state as
        // a stable project with no full release.
        Channel::Preview => fetch_newest(RELEASES_API_URL, cancel),
    }
}

/// Fetches one release's JSON.
fn fetch_one(url: &str, cancel: &AtomicBool) -> Result<Release> {
    let body = fetch_body(url, cancel)?;
    parse_release(&body)
}

/// Fetches the releases list and picks the newest release in it.
///
/// The list holds pre-releases as well as full ones. The newest is the
/// highest version, which is what a preview wants: a full release if there
/// is one, and otherwise the newest pre-release.
fn fetch_newest(url: &str, cancel: &AtomicBool) -> Result<Release> {
    let body = fetch_body(url, cancel)?;
    newest_release(&body)
}

/// The newest release in a releases list.
///
/// The list holds pre-releases as well as full ones, newest first. The
/// newest is the highest version: a full release if there is one, and
/// otherwise the newest pre-release. A tag that is not a plain version is
/// skipped, the way the stable channel refuses it.
fn newest_release(body: &str) -> Result<Release> {
    let releases: Vec<GhRelease> = serde_json::from_str(body).map_err(|err| {
        log::warn!("update check: unexpected release list: {err}");
        anyhow!(CHECK_FAILED)
    })?;
    let newest = releases
        .into_iter()
        .filter_map(|release| {
            let version = release.tag_name.trim_start_matches('v').to_string();
            parse_version(&version).map(|parsed| (parsed, release))
        })
        .max_by_key(|(parsed, _)| *parsed)
        .map(|(_, release)| release);
    let Some(newest) = newest else {
        log::warn!("update check: the project has published no release");
        return Err(NoRelease.into());
    };
    Ok(Release {
        version: newest.tag_name.trim_start_matches('v').to_string(),
        page_url: newest.html_url,
        assets: newest
            .assets
            .into_iter()
            .filter(|asset| asset.browser_download_url.starts_with("https://"))
            .map(|asset| Asset {
                name: asset.name,
                url: asset.browser_download_url,
                size: asset.size,
            })
            .collect(),
    })
}

/// Downloads `url` and returns its body, with the HTTP status when it
/// failed.
fn fetch_body(url: &str, cancel: &AtomicBool) -> Result<String> {
    let output = run_captured(
        Command::new("curl")
            // -q first: ~/.curlrc must not change the request or -w output.
            .args([
                "-q",
                "-sS",
                "-f",
                "-L",
                "--proto",
                "=https",
                "--max-time",
                "20",
            ])
            .args(["-H", "Accept: application/vnd.github+json"])
            .args(["-A", "Lumina"])
            // The status, even when curl fails: 404 says "no release", not
            // "no connection".
            .args(["-w", &format!("\n{STATUS_MARKER}%{{http_code}}")])
            .args(["--", url]),
        cancel,
        CHECK_TIMEOUT,
    )
    .context(CHECK_FAILED)?;
    let text = String::from_utf8_lossy(&output.stdout);
    let (body, status) = split_status(&text);
    if !output.status.success() {
        log::warn!(
            "update check failed ({status:?}): {}",
            String::from_utf8_lossy(&output.stderr).trim()
        );
        return Err(release_error(status));
    }
    Ok(body.to_string())
}

/// The body curl wrote, and the HTTP status it reported.
///
/// The status comes after the body, marked, so a body containing newlines
/// does not confuse the split. `None` when curl wrote no status at all.
fn split_status(stdout: &str) -> (&str, Option<u16>) {
    let Some((body, status)) = stdout.rsplit_once(STATUS_MARKER) else {
        return (stdout, None);
    };
    let status = status.trim().parse::<u16>().ok();
    (body.trim_end_matches('\n'), status)
}

/// The error a failed check reports.
///
/// A 404 means GitHub has no full release: every release is a pre-release or
/// a draft. That is not a connection problem, so it must not be reported as
/// one. Every other failure is.
fn release_error(status: Option<u16>) -> anyhow::Error {
    if status == Some(404) {
        NoRelease.into()
    } else {
        anyhow!(CHECK_FAILED)
    }
}

/// Reads GitHub's release JSON. The manifest names the files and their
/// hashes, so every asset is kept for the manifest to point at.
pub fn parse_release(json: &str) -> Result<Release> {
    let release: GhRelease = serde_json::from_str(json).map_err(|err| {
        log::warn!("update check: unexpected release data: {err}");
        anyhow!(CHECK_FAILED)
    })?;
    let version = release.tag_name.trim_start_matches('v').to_string();
    if parse_version(&version).is_none() {
        log::warn!("update check: unexpected tag {:?}", release.tag_name);
        return Err(anyhow!(CHECK_FAILED));
    }
    let assets = release
        .assets
        .into_iter()
        .filter(|asset| asset.browser_download_url.starts_with("https://"))
        .map(|asset| Asset {
            name: asset.name,
            url: asset.browser_download_url,
            size: asset.size,
        })
        .collect();
    Ok(Release {
        version,
        page_url: release.html_url,
        assets,
    })
}

/// Downloads and verifies the release's signed manifest.
pub fn fetch_manifest(
    release: &Release,
    cancel: &AtomicBool,
    progress: &ProgressCallback,
) -> Result<manifest::UpdateManifest> {
    let (Some(manifest_asset), Some(signature_asset)) =
        (release.manifest(), release.manifest_signature())
    else {
        log::warn!("update: {} has no signed update manifest", release.version);
        bail!(NO_DOWNLOAD);
    };
    let dir = std::env::temp_dir().join(format!(
        "lumina-update-manifest-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or_default()
    ));
    std::fs::create_dir_all(&dir).context(NO_DOWNLOAD)?;
    let result = (|| {
        let manifest_path = dir.join(manifest::MANIFEST_NAME);
        let signature_path = dir.join(manifest::SIGNATURE_NAME);
        download::download(
            &manifest_asset.url,
            &manifest_path,
            cancel,
            MANIFEST_TIMEOUT,
            Some(manifest_asset.size),
            progress,
        )?;
        download::download(
            &signature_asset.url,
            &signature_path,
            cancel,
            MANIFEST_TIMEOUT,
            Some(signature_asset.size),
            progress,
        )?;
        if std::fs::metadata(&manifest_path)
            .map(|m| m.len() > manifest::MAX_MANIFEST_BYTES)
            .unwrap_or(true)
        {
            log::warn!("update: manifest is missing or too large");
            bail!(NO_DOWNLOAD);
        }
        let bytes = std::fs::read(&manifest_path).context(NO_DOWNLOAD)?;
        let signature = std::fs::read_to_string(&signature_path).context(NO_DOWNLOAD)?;
        // Details name the manifest internals; users get the plain sentence.
        let parsed = manifest::verify(&bytes, &signature).map_err(|err| {
            log::warn!("update: {err:#}");
            anyhow!(NO_DOWNLOAD)
        })?;
        if parsed.version != release.version {
            log::warn!(
                "update: manifest says {} but the release is {}",
                parsed.version,
                release.version
            );
            bail!(NO_DOWNLOAD);
        }
        Ok(parsed)
    })();
    let _ = std::fs::remove_dir_all(&dir);
    result
}

/// The macOS zip for `arch` (`std::env::consts::ARCH`): the universal build,
/// else this architecture's.
pub fn macos_artifact<'a>(
    manifest: &'a manifest::UpdateManifest,
    arch: &str,
) -> Option<&'a manifest::UpdateArtifact> {
    let arch = if arch == "aarch64" { "arm64" } else { arch };
    manifest
        .artifact("macos-universal")
        .or_else(|| manifest.artifact(&format!("macos-{arch}")))
}

/// How this Linux copy was installed. macOS updates itself; Linux hands the
/// install to the package manager, which owns `/usr/bin` and the sandbox.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PackageKind {
    Flatpak,
    /// A Debian package under `/usr/bin`, installed with apt.
    Deb,
    /// A build we can't classify; offer the release page.
    Unknown,
}

/// The running copy's package kind. Only Linux has one today.
pub fn package_kind() -> PackageKind {
    if !cfg!(target_os = "linux") {
        return PackageKind::Unknown;
    }
    if Path::new("/.flatpak-info").exists() || std::env::var_os("FLATPAK_ID").is_some() {
        return PackageKind::Flatpak;
    }
    let beside_system = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(Path::to_path_buf))
        .is_some_and(|dir| dir == Path::new("/usr/bin"));
    if beside_system {
        PackageKind::Deb
    } else {
        PackageKind::Unknown
    }
}

/// What the About page says when a newer release exists but this build must
/// not replace itself.
pub fn managed_message(kind: PackageKind, version: &str) -> String {
    match kind {
        PackageKind::Flatpak => format!(
            "Lumina {version} is available. Update it from Flathub in your software center."
        ),
        PackageKind::Deb => format!(
            "Lumina {version} is available. Install it with your package manager or download the .deb."
        ),
        PackageKind::Unknown => {
            format!("Lumina {version} is available. Download it from the release page.")
        }
    }
}

/// `major.minor.patch`; anything else (a pre-release suffix) is `None`.
pub(crate) fn parse_version(version: &str) -> Option<(u64, u64, u64)> {
    let mut parts = version.split('.').map(|p| p.parse::<u64>().ok());
    let v = (parts.next()??, parts.next()??, parts.next()??);
    parts.next().is_none().then_some(v)
}

/// Whether `candidate` is a newer version than `current`.
pub fn is_newer(candidate: &str, current: &str) -> bool {
    match (parse_version(candidate), parse_version(current)) {
        (Some(c), Some(cur)) => c > cur,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::update::manifest::{UpdateArtifact, UpdateManifest};
    use std::collections::BTreeMap;

    const RELEASE: &str = r#"{
        "tag_name": "v0.3.0",
        "html_url": "https://github.com/raysca/lumina/releases/tag/v0.3.0",
        "assets": [
            {"name": "Lumina-v0.3.0.dmg", "browser_download_url": "https://example.test/a.dmg"},
            {"name": "Lumina-v0.3.0-macos-arm64.zip", "browser_download_url": "https://example.test/arm.zip"},
            {"name": "update.json", "browser_download_url": "https://example.test/update.json"},
            {"name": "update.json.sig", "browser_download_url": "https://example.test/update.json.sig"},
            {"name": "insecure.zip", "browser_download_url": "http://example.test/insecure.zip"},
            {"name": "SHA256SUMS.txt", "browser_download_url": "https://example.test/sums"}
        ]
    }"#;

    fn artifact(name: &str) -> UpdateArtifact {
        UpdateArtifact {
            name: name.to_string(),
            sha256: "a".repeat(64),
        }
    }

    fn manifest(entries: &[(&str, &str)]) -> UpdateManifest {
        UpdateManifest {
            version: "0.3.0".into(),
            page_url: "https://example.test/release".into(),
            artifacts: entries
                .iter()
                .map(|(key, name)| (key.to_string(), artifact(name)))
                .collect::<BTreeMap<_, _>>(),
        }
    }

    #[test]
    fn release_keeps_https_assets_and_finds_the_manifest() {
        let release = parse_release(RELEASE).expect("valid release JSON parses");
        assert_eq!(release.version, "0.3.0", "the tag's v is dropped");
        assert!(release.asset("Lumina-v0.3.0.dmg").is_some());
        assert!(
            release.asset("insecure.zip").is_none(),
            "an http asset is never used"
        );
        assert_eq!(
            release.manifest().map(|asset| asset.name.as_str()),
            Some("update.json")
        );
        assert_eq!(
            release
                .manifest_signature()
                .map(|asset| asset.name.as_str()),
            Some("update.json.sig")
        );
    }

    #[test]
    fn macos_artifact_prefers_the_universal_zip() {
        let m = manifest(&[
            ("macos-arm64", "Lumina-v0.3.0-macos-arm64.zip"),
            ("macos-universal", "Lumina-v0.3.0-macos-universal.zip"),
        ]);
        assert_eq!(
            macos_artifact(&m, "x86_64").map(|a| a.name.as_str()),
            Some("Lumina-v0.3.0-macos-universal.zip"),
            "the universal build runs on every Mac, so it wins"
        );
    }

    #[test]
    fn macos_artifact_falls_back_to_this_architecture() {
        let m = manifest(&[
            ("macos-arm64", "Lumina-v0.3.0-macos-arm64.zip"),
            ("macos-x86_64", "Lumina-v0.3.0-macos-x86_64.zip"),
        ]);
        assert_eq!(
            macos_artifact(&m, "aarch64").map(|a| a.name.as_str()),
            Some("Lumina-v0.3.0-macos-arm64.zip"),
            "an Apple silicon Mac takes the arm64 zip"
        );
        let none = manifest(&[("macos-x86_64", "Lumina-v0.3.0-macos-x86_64.zip")]);
        assert!(
            macos_artifact(&none, "aarch64").is_none(),
            "no build for this Mac means no automatic install"
        );
    }

    #[test]
    fn release_refuses_odd_tags() {
        let beta = RELEASE.replace("v0.3.0\"", "v0.3.0-beta\"");
        assert!(
            parse_release(&beta).is_err(),
            "a pre-release tag is refused"
        );
        assert!(parse_release("<html>").is_err(), "a web page is refused");
    }

    /// A releases list, the way GitHub returns it: newest first, with a
    /// pre-release and a full release side by side.
    const RELEASES: &str = r#"[
        {
            "tag_name": "v0.3.0",
            "html_url": "https://github.com/raysca/lumina/releases/tag/v0.3.0",
            "prerelease": true,
            "assets": [
                {"name": "update.json", "browser_download_url": "https://example.test/update.json", "size": 443},
                {"name": "insecure.zip", "browser_download_url": "http://example.test/insecure.zip"}
            ]
        },
        {
            "tag_name": "v0.2.0",
            "html_url": "https://github.com/raysca/lumina/releases/tag/v0.2.0",
            "prerelease": true,
            "assets": []
        }
    ]"#;

    #[test]
    fn the_newest_release_in_the_list_is_the_newest_version() {
        let release = newest_release(RELEASES).expect("the list has a release");
        assert_eq!(release.version, "0.3.0", "the highest version wins");
        assert_eq!(
            release.page_url,
            "https://github.com/raysca/lumina/releases/tag/v0.3.0"
        );
        assert_eq!(release.assets.len(), 1, "an http asset is never used");
        assert_eq!(release.assets[0].size, 443, "the size comes through");
    }

    #[test]
    fn a_list_with_nothing_in_it_is_no_release() {
        assert!(
            newest_release("[]").is_err(),
            "an empty list means the project has published nothing"
        );
        assert!(
            newest_release("[{\"tag_name\": \"v0.3.0-beta\", \"html_url\": \"x\"}]").is_err(),
            "a tag that is not a plain version is not a release"
        );
    }

    #[test]
    fn a_missing_release_is_not_a_connection_failure() {
        // GitHub answers 404 when every release is a pre-release or a draft.
        let missing = release_error(Some(404));
        assert!(
            missing.downcast_ref::<NoRelease>().is_some(),
            "no full release is its own state, not a dead connection"
        );
        assert_eq!(missing.to_string(), NO_RELEASE);
        for status in [Some(500), Some(403), Some(200), None] {
            let error = release_error(status);
            assert!(
                error.downcast_ref::<NoRelease>().is_none(),
                "only a 404 means no release ({status:?})"
            );
            assert_eq!(error.to_string(), CHECK_FAILED);
        }
    }

    #[test]
    fn the_status_is_split_from_the_body() {
        let (body, status) = split_status("{\"tag_name\":\"v1.0.0\"}\nLUMINA_HTTP_STATUS:200");
        assert_eq!(body, "{\"tag_name\":\"v1.0.0\"}");
        assert_eq!(status, Some(200));
        // A body with newlines must not confuse the split.
        let (body, status) = split_status("line one\nline two\nLUMINA_HTTP_STATUS:404");
        assert_eq!(body, "line one\nline two");
        assert_eq!(status, Some(404));
        // No marker at all: no status, and the body is all of it.
        let (body, status) = split_status("plain text");
        assert_eq!(body, "plain text");
        assert_eq!(status, None);
    }

    #[test]
    fn an_asset_keeps_the_size_github_reports() {
        let release = parse_release(RELEASE).expect("valid release JSON parses");
        let dmg = release
            .asset("Lumina-v0.3.0.dmg")
            .expect("the dmg is listed");
        assert_eq!(dmg.size, 0, "a fixture without sizes parses with none");
        let sized = RELEASE.replace(
            r#"{"name": "Lumina-v0.3.0.dmg", "browser_download_url": "https://example.test/a.dmg"}"#,
            r#"{"name": "Lumina-v0.3.0.dmg", "browser_download_url": "https://example.test/a.dmg", "size": 4096}"#,
        );
        let release = parse_release(&sized).expect("valid release JSON parses");
        assert_eq!(
            release.asset("Lumina-v0.3.0.dmg").map(|asset| asset.size),
            Some(4096),
            "the size comes through for the progress bar"
        );
    }

    #[test]
    fn version_comparison() {
        assert!(is_newer("0.3.0", "0.2.9"));
        assert!(
            is_newer("1.0.0", "0.10.0"),
            "numbers compare as numbers, not text"
        );
        assert!(
            !is_newer("0.2.0", "0.2.0"),
            "the same version is not an update"
        );
        assert!(!is_newer("0.1.9", "0.2.0"), "never offer a downgrade");
        assert!(
            !is_newer("0.3.0-beta", "0.2.0"),
            "pre-releases are never offered"
        );
        assert!(!is_newer("0.3", "0.2.0"));
    }

    #[test]
    fn managed_updates_name_the_package_manager() {
        assert!(managed_message(PackageKind::Flatpak, "0.3.0").contains("Flathub"));
        assert!(managed_message(PackageKind::Deb, "0.3.0").contains("package manager"));
        assert!(managed_message(PackageKind::Unknown, "0.3.0").contains("release page"));
    }
}
